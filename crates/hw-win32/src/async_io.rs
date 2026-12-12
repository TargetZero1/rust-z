use crate::handle::{OwnedHandle, to_wide_null};
use hdrhistogram::Histogram;
use hw_model::{HwError, Result};
use rand_xoshiro::Xoshiro256PlusPlus;
use rand_xoshiro::rand_core::{Rng, SeedableRng};
use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{
    ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows::Win32::Storage::FileSystem::{
    CREATE_ALWAYS, CreateFileW, FILE_BEGIN, FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_NO_BUFFERING,
    FILE_FLAG_OVERLAPPED, FILE_FLAG_WRITE_THROUGH, FILE_SHARE_READ, FILE_SHARE_WRITE, ReadFile,
    SetEndOfFile, SetFilePointerEx, WriteFile,
};
use windows::Win32::System::IO::{
    CancelIoEx, CreateIoCompletionPort, GetQueuedCompletionStatus, OVERLAPPED,
    PostQueuedCompletionStatus,
};
use windows::core::PCWSTR;

const PAGE_ALIGN: usize = 4096;
const SENTINEL_BASE: usize = 0xDEAD_0000;
const IO_KEY: usize = 1;
static NEXT_PHASE_ID: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone)]
pub struct DiskIoStats {
    pub total_bytes: u64,
    pub total_ops: u64,
    pub elapsed_secs: f64,
    pub avg_latency_us: f64,
    pub p99_latency_us: f64,
}

#[derive(Debug, Clone)]
pub struct DiskPhaseConfig {
    pub block_bytes: usize,
    pub queue_depth: usize,
    pub threads: usize,
    pub random: bool,
    pub is_write: bool,
    pub duration_secs: f64,
}

/// 4 KiB-aligned buffer required for `FILE_FLAG_NO_BUFFERING` direct I/O.
struct AlignedBuf {
    ptr: *mut u8,
    layout: Layout,
}

// SAFETY: `AlignedBuf` uniquely owns its heap allocation and is never aliased across threads.
unsafe impl Send for AlignedBuf {}

impl AlignedBuf {
    fn new_zeroed(size: usize) -> Result<Self> {
        let aligned_size = size.max(PAGE_ALIGN).next_multiple_of(PAGE_ALIGN);
        let layout = Layout::from_size_align(aligned_size, PAGE_ALIGN)
            .map_err(|e| HwError::InvalidInput(format!("invalid aligned buffer layout: {e}")))?;
        let ptr = unsafe { alloc_zeroed(layout) };
        if ptr.is_null() {
            return Err(HwError::Platform(
                "failed to allocate 4 KiB-aligned I/O buffer".into(),
            ));
        }
        Ok(Self { ptr, layout })
    }

    fn as_slice_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.layout.size()) }
    }

    fn as_slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.layout.size()) }
    }

    fn fill_random(&mut self, rng: &mut Xoshiro256PlusPlus) {
        rng.fill_bytes(self.as_slice_mut());
    }
}

impl Drop for AlignedBuf {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                dealloc(self.ptr, self.layout);
            }
        }
    }
}

/// Per-in-flight async I/O slot. `overlapped` MUST remain the first field (`#[repr(C)]`)
/// so `*mut OVERLAPPED` returned by `GetQueuedCompletionStatus` safely casts back to `*mut IoSlot`.
#[repr(C)]
struct IoSlot {
    overlapped: OVERLAPPED,
    buf: AlignedBuf,
    started_at: Instant,
    rng: Xoshiro256PlusPlus,
}

// SAFETY: An `IoSlot` is owned either by the kernel (while in-flight) or exclusively by the
// thread that popped its `OVERLAPPED` pointer from the IOCP.
unsafe impl Send for IoSlot {}

impl IoSlot {
    fn new(block_bytes: usize, seed: u64) -> Result<Box<Self>> {
        let mut rng = Xoshiro256PlusPlus::seed_from_u64(seed);
        let mut buf = AlignedBuf::new_zeroed(block_bytes)?;
        buf.fill_random(&mut rng);
        Ok(Box::new(Self {
            overlapped: OVERLAPPED::default(),
            buf,
            started_at: Instant::now(),
            rng,
        }))
    }

    fn set_offset(&mut self, offset: u64) {
        self.overlapped = OVERLAPPED::default();
        self.overlapped.Anonymous.Anonymous.Offset = (offset & 0xFFFF_FFFF) as u32;
        self.overlapped.Anonymous.Anonymous.OffsetHigh = (offset >> 32) as u32;
    }
}

/// Preallocated unbuffered Win32 IOCP benchmark file (`NO_BUFFERING | WRITE_THROUGH | OVERLAPPED | DELETE_ON_CLOSE`).
pub struct UnbufferedBenchFile {
    file: OwnedHandle,
    iocp: OwnedHandle,
    file_size_bytes: u64,
}

impl UnbufferedBenchFile {
    /// Create and preallocate a non-compressible random-filled unbuffered benchmark file in `target_dir`.
    pub fn create_preallocated(
        target_dir: &Path,
        file_size_bytes: u64,
        cancel: &AtomicBool,
    ) -> Result<Self> {
        if cancel.load(Ordering::Relaxed) {
            return Err(HwError::Cancelled);
        }
        if !target_dir.exists() {
            return Err(HwError::InvalidInput(format!(
                "benchmark target directory does not exist: {}",
                target_dir.display()
            )));
        }

        let aligned_size = file_size_bytes
            .max(PAGE_ALIGN as u64)
            .next_multiple_of(PAGE_ALIGN as u64);

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let file_path =
            target_dir.join(format!("rustz_bench_{}_{}.tmp", std::process::id(), stamp));
        let path_w = to_wide_null(&file_path);

        let flags = FILE_FLAG_NO_BUFFERING
            | FILE_FLAG_WRITE_THROUGH
            | FILE_FLAG_OVERLAPPED
            | FILE_FLAG_DELETE_ON_CLOSE;

        let file_raw = unsafe {
            CreateFileW(
                PCWSTR(path_w.as_ptr()),
                GENERIC_READ.0 | GENERIC_WRITE.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                CREATE_ALWAYS,
                flags,
                None,
            )
            .map_err(|e| {
                HwError::Platform(format!(
                    "CreateFileW failed for {}: {e}",
                    file_path.display()
                ))
            })?
        };
        let file = OwnedHandle::new(file_raw)
            .ok_or_else(|| HwError::Platform("CreateFileW returned invalid handle".into()))?;

        // Reserve exact file size upfront.
        unsafe {
            SetFilePointerEx(file.as_raw(), aligned_size as i64, None, FILE_BEGIN)
                .map_err(|e| HwError::Platform(format!("SetFilePointerEx failed: {e}")))?;
            SetEndOfFile(file.as_raw())
                .map_err(|e| HwError::Platform(format!("SetEndOfFile failed: {e}")))?;
        }

        // Bind file handle to a dedicated Win32 I/O Completion Port.
        let iocp_raw = unsafe {
            CreateIoCompletionPort(file.as_raw(), None, IO_KEY, 0)
                .map_err(|e| HwError::Platform(format!("CreateIoCompletionPort failed: {e}")))?
        };
        let iocp = OwnedHandle::new(iocp_raw).ok_or_else(|| {
            HwError::Platform("CreateIoCompletionPort returned invalid handle".into())
        })?;

        let bench_file = Self {
            file,
            iocp,
            file_size_bytes: aligned_size,
        };

        // Fill the preallocated file with non-compressible Xoshiro256PlusPlus data so SSDs cannot
        // cheat via sparse/zero-page compression.
        bench_file.prepopulate_random(cancel)?;

        Ok(bench_file)
    }

    pub fn file_size_bytes(&self) -> u64 {
        self.file_size_bytes
    }

    fn prepopulate_random(&self, cancel: &AtomicBool) -> Result<()> {
        const CHUNK_BYTES: usize = 1024 * 1024; // 1 MiB
        let chunk_size = (self.file_size_bytes as usize)
            .min(CHUNK_BYTES)
            .next_multiple_of(PAGE_ALIGN);
        let qd = 4usize;

        let mut slots: Vec<Box<IoSlot>> = (0..qd)
            .map(|i| IoSlot::new(chunk_size, 0x9E37_79B9_7F4A_7C15u64.wrapping_add(i as u64)))
            .collect::<Result<Vec<_>>>()?;

        let mut next_offset: u64 = 0;
        let mut in_flight: usize = 0;

        // Kick off initial pipeline
        for slot in &mut slots {
            if next_offset >= self.file_size_bytes || cancel.load(Ordering::Relaxed) {
                break;
            }
            let remaining = (self.file_size_bytes - next_offset) as usize;
            let len = remaining.min(chunk_size).next_multiple_of(PAGE_ALIGN);
            slot.set_offset(next_offset);
            next_offset += len as u64;

            if submit_write(self.file.as_raw(), slot.as_mut(), len)? {
                in_flight += 1;
            }
        }

        let mut cancelled = cancel.load(Ordering::Relaxed);
        let mut first_err: Option<HwError> = None;

        while in_flight > 0 {
            if !cancelled && cancel.load(Ordering::Relaxed) {
                cancelled = true;
                unsafe {
                    let _ = CancelIoEx(self.file.as_raw(), None);
                }
            }

            let mut bytes_tx: u32 = 0;
            let mut comp_key: usize = 0;
            let mut ov_ptr: *mut OVERLAPPED = std::ptr::null_mut();

            let ok = unsafe {
                GetQueuedCompletionStatus(
                    self.iocp.as_raw(),
                    &mut bytes_tx,
                    &mut comp_key,
                    &mut ov_ptr,
                    500,
                )
            };

            if ov_ptr.is_null() {
                continue;
            }
            in_flight -= 1;

            if ok.is_err() && !cancelled && first_err.is_none() {
                first_err = Some(HwError::Platform(
                    "unbuffered preallocation write failed".into(),
                ));
            }

            if !cancelled && first_err.is_none() && next_offset < self.file_size_bytes {
                let slot = unsafe { &mut *ov_ptr.cast::<IoSlot>() };
                let remaining = (self.file_size_bytes - next_offset) as usize;
                let len = remaining.min(chunk_size).next_multiple_of(PAGE_ALIGN);
                slot.set_offset(next_offset);
                next_offset += len as u64;
                match submit_write(self.file.as_raw(), slot, len) {
                    Ok(true) => in_flight += 1,
                    Ok(false) => {}
                    Err(e) => {
                        first_err = Some(e);
                    }
                }
            }
        }

        if cancelled {
            return Err(HwError::Cancelled);
        }
        if let Some(e) = first_err {
            return Err(e);
        }
        Ok(())
    }

    /// Execute one CrystalDiskMark-style async IOCP read/write phase across `cfg.threads`
    /// maintaining `cfg.queue_depth` in-flight `OVERLAPPED` operations per thread.
    pub fn run_phase(&self, cfg: &DiskPhaseConfig, cancel: &AtomicBool) -> Result<DiskIoStats> {
        if cancel.load(Ordering::Relaxed) {
            return Err(HwError::Cancelled);
        }
        if cfg.block_bytes == 0 || !cfg.block_bytes.is_multiple_of(PAGE_ALIGN) {
            return Err(HwError::InvalidInput(format!(
                "block_bytes ({}) must be a non-zero multiple of 4096",
                cfg.block_bytes
            )));
        }
        if (cfg.block_bytes as u64) > self.file_size_bytes {
            return Err(HwError::InvalidInput(format!(
                "block_bytes ({}) exceeds file_size_bytes ({})",
                cfg.block_bytes, self.file_size_bytes
            )));
        }

        let threads = cfg.threads.max(1);
        let qd = cfg.queue_depth.max(1);
        let total_slots = threads.saturating_mul(qd);
        let num_blocks = (self.file_size_bytes / cfg.block_bytes as u64).max(1);
        let duration = Duration::from_secs_f64(cfg.duration_secs.max(0.1));
        let phase_sentinel =
            SENTINEL_BASE.wrapping_add(NEXT_PHASE_ID.fetch_add(1, Ordering::Relaxed));

        // Drain any stale sentinel packets before launching this phase.
        self.drain_stale_sentinels();

        // Pre-allocate all IoSlots upfront so their addresses remain stable until all in-flight I/Os drain.
        let mut slots: Vec<Box<IoSlot>> = (0..total_slots)
            .map(|i| {
                let seed =
                    0xA076_1D64_78BD_642Fu64 ^ ((i as u64).wrapping_mul(0xE703_7ED1_A0B4_28DB));
                IoSlot::new(cfg.block_bytes, seed)
            })
            .collect::<Result<Vec<_>>>()?;

        let in_flight = AtomicUsize::new(0);
        let seq_block = AtomicU64::new(0);
        let total_bytes = AtomicU64::new(0);
        let total_ops = AtomicU64::new(0);
        let stopping = AtomicBool::new(false);
        let io_failed = AtomicBool::new(false);

        let start = Instant::now();
        let deadline = start + duration;

        // Launch initial queue_depth * threads async I/O operations.
        for slot in &mut slots {
            if cancel.load(Ordering::Relaxed) {
                stopping.store(true, Ordering::Release);
                break;
            }
            let offset = next_io_offset(
                cfg.random,
                num_blocks,
                cfg.block_bytes as u64,
                &seq_block,
                &mut slot.rng,
            );
            slot.set_offset(offset);
            slot.started_at = Instant::now();

            let submitted = if cfg.is_write {
                submit_write(self.file.as_raw(), slot.as_mut(), cfg.block_bytes)
            } else {
                submit_read(self.file.as_raw(), slot.as_mut(), cfg.block_bytes)
            };

            match submitted {
                Ok(true) => {
                    in_flight.fetch_add(1, Ordering::AcqRel);
                }
                Ok(false) => {}
                Err(_) => {
                    io_failed.store(true, Ordering::Release);
                    stopping.store(true, Ordering::Release);
                    break;
                }
            }
        }

        let file_raw_val = self.file.as_raw().0 as usize;
        let iocp_raw_val = self.iocp.as_raw().0 as usize;
        let block_bytes = cfg.block_bytes;
        let is_write = cfg.is_write;
        let is_random = cfg.random;

        let mut thread_hists: Vec<Histogram<u64>> = Vec::with_capacity(threads);

        std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(threads);
            for _ in 0..threads {
                let in_flight_ref = &in_flight;
                let seq_block_ref = &seq_block;
                let total_bytes_ref = &total_bytes;
                let total_ops_ref = &total_ops;
                let stopping_ref = &stopping;
                let io_failed_ref = &io_failed;

                handles.push(scope.spawn(move || {
                    let mut hist = Histogram::<u64>::new_with_bounds(1, 60_000_000, 3)
                        .expect("valid histogram bounds");
                    let file_handle = HANDLE(file_raw_val as *mut _);
                    let iocp_handle = HANDLE(iocp_raw_val as *mut _);

                    loop {
                        if cancel.load(Ordering::Relaxed)
                            && !stopping_ref.swap(true, Ordering::AcqRel)
                        {
                            unsafe {
                                let _ = CancelIoEx(file_handle, None);
                            }
                        }

                        let mut bytes_tx: u32 = 0;
                        let mut comp_key: usize = 0;
                        let mut ov_ptr: *mut OVERLAPPED = std::ptr::null_mut();

                        let status = unsafe {
                            GetQueuedCompletionStatus(
                                iocp_handle,
                                &mut bytes_tx,
                                &mut comp_key,
                                &mut ov_ptr,
                                50,
                            )
                        };

                        if comp_key == phase_sentinel {
                            break;
                        }
                        if comp_key >= SENTINEL_BASE {
                            // Ignore any stale sentinel from an earlier phase.
                            continue;
                        }

                        if ov_ptr.is_null() {
                            if in_flight_ref.load(Ordering::Acquire) == 0
                                && (stopping_ref.load(Ordering::Acquire)
                                    || Instant::now() >= deadline)
                            {
                                break;
                            }
                            continue;
                        }

                        let slot = unsafe { &mut *ov_ptr.cast::<IoSlot>() };
                        let lat_us =
                            slot.started_at.elapsed().as_micros().clamp(1, 60_000_000) as u64;

                        if status.is_ok() && bytes_tx > 0 {
                            total_bytes_ref.fetch_add(bytes_tx as u64, Ordering::Relaxed);
                            total_ops_ref.fetch_add(1, Ordering::Relaxed);
                            let _ = hist.record(lat_us);
                        } else if !stopping_ref.load(Ordering::Acquire)
                            && !cancel.load(Ordering::Relaxed)
                        {
                            io_failed_ref.store(true, Ordering::Release);
                            stopping_ref.store(true, Ordering::Release);
                        }

                        let should_stop = stopping_ref.load(Ordering::Acquire)
                            || cancel.load(Ordering::Relaxed)
                            || Instant::now() >= deadline;

                        if !should_stop {
                            let offset = next_io_offset(
                                is_random,
                                num_blocks,
                                block_bytes as u64,
                                seq_block_ref,
                                &mut slot.rng,
                            );
                            slot.set_offset(offset);
                            slot.started_at = Instant::now();

                            let res = if is_write {
                                submit_write(file_handle, slot, block_bytes)
                            } else {
                                submit_read(file_handle, slot, block_bytes)
                            };
                            match res {
                                Ok(true) => {
                                    // Replaced the completed in-flight op 1-for-1.
                                    continue;
                                }
                                Ok(false) => {}
                                Err(_) => {
                                    io_failed_ref.store(true, Ordering::Release);
                                    stopping_ref.store(true, Ordering::Release);
                                }
                            }
                        } else {
                            stopping_ref.store(true, Ordering::Release);
                        }

                        // Op was not resubmitted: decrement in_flight. If last op drained, wake sibling workers.
                        let prev = in_flight_ref.fetch_sub(1, Ordering::AcqRel);
                        if prev == 1 {
                            for _ in 0..threads.saturating_sub(1) {
                                unsafe {
                                    let _ = PostQueuedCompletionStatus(
                                        iocp_handle,
                                        0,
                                        phase_sentinel,
                                        None,
                                    );
                                }
                            }
                            break;
                        }
                    }

                    hist
                }));
            }

            // If zero ops were successfully queued initially, immediately wake workers.
            if in_flight.load(Ordering::Acquire) == 0 {
                for _ in 0..threads {
                    unsafe {
                        let _ =
                            PostQueuedCompletionStatus(self.iocp.as_raw(), 0, phase_sentinel, None);
                    }
                }
            }

            for h in handles {
                if let Ok(hist) = h.join() {
                    thread_hists.push(hist);
                }
            }
        });

        // Drain any unconsumed sentinel packets (e.g. if a worker exited via timeout).
        self.drain_stale_sentinels();

        // All worker threads joined and all in_flight I/Os drained before `slots` drops.
        debug_assert_eq!(in_flight.load(Ordering::Acquire), 0);
        drop(slots);

        if cancel.load(Ordering::Relaxed) {
            return Err(HwError::Cancelled);
        }
        if io_failed.load(Ordering::Acquire) && total_ops.load(Ordering::Relaxed) == 0 {
            return Err(HwError::Platform(
                "unbuffered IOCP disk I/O phase failed".into(),
            ));
        }

        let elapsed_secs = start.elapsed().as_secs_f64().max(1e-6);
        let mut merged =
            Histogram::<u64>::new_with_bounds(1, 60_000_000, 3).expect("valid histogram bounds");
        for h in &thread_hists {
            let _ = merged.add(h);
        }

        let avg_latency_us = if merged.is_empty() {
            0.0
        } else {
            merged.mean()
        };
        let p99_latency_us = if merged.is_empty() {
            0.0
        } else {
            merged.value_at_quantile(0.99) as f64
        };

        Ok(DiskIoStats {
            total_bytes: total_bytes.load(Ordering::Relaxed),
            total_ops: total_ops.load(Ordering::Relaxed),
            elapsed_secs,
            avg_latency_us,
            p99_latency_us,
        })
    }

    fn drain_stale_sentinels(&self) {
        loop {
            let mut bytes_tx: u32 = 0;
            let mut comp_key: usize = 0;
            let mut ov_ptr: *mut OVERLAPPED = std::ptr::null_mut();
            let res = unsafe {
                GetQueuedCompletionStatus(
                    self.iocp.as_raw(),
                    &mut bytes_tx,
                    &mut comp_key,
                    &mut ov_ptr,
                    0,
                )
            };
            if res.is_err() && ov_ptr.is_null() {
                break;
            }
        }
    }
}

impl Drop for UnbufferedBenchFile {
    fn drop(&mut self) {
        let raw = self.file.as_raw();
        if !raw.is_invalid() && raw != INVALID_HANDLE_VALUE && !raw.0.is_null() {
            unsafe {
                let _ = CancelIoEx(raw, None);
            }
        }
    }
}

fn next_io_offset(
    random: bool,
    num_blocks: u64,
    block_bytes: u64,
    seq_block: &AtomicU64,
    rng: &mut Xoshiro256PlusPlus,
) -> u64 {
    let idx = if random {
        rng.next_u64() % num_blocks
    } else {
        seq_block.fetch_add(1, Ordering::Relaxed) % num_blocks
    };
    idx * block_bytes
}

/// Submit an async `WriteFile` onto an IOCP-bound file handle.
/// Returns `Ok(true)` if an IOCP completion packet is guaranteed to arrive.
fn submit_write(handle: HANDLE, slot: &mut IoSlot, len: usize) -> Result<bool> {
    let slice = &slot.buf.as_slice()[..len];
    let ov_ptr = &mut slot.overlapped as *mut OVERLAPPED;
    let res = unsafe { WriteFile(handle, Some(slice), None, Some(ov_ptr)) };
    match res {
        Ok(()) => Ok(true),
        Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => Ok(true),
        Err(e) => Err(HwError::Platform(format!("async WriteFile failed: {e}"))),
    }
}

/// Submit an async `ReadFile` onto an IOCP-bound file handle.
/// Returns `Ok(true)` if an IOCP completion packet is guaranteed to arrive.
fn submit_read(handle: HANDLE, slot: &mut IoSlot, len: usize) -> Result<bool> {
    let slice = &mut slot.buf.as_slice_mut()[..len];
    let ov_ptr = &mut slot.overlapped as *mut OVERLAPPED;
    let res = unsafe { ReadFile(handle, Some(slice), None, Some(ov_ptr)) };
    match res {
        Ok(()) => Ok(true),
        Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => Ok(true),
        Err(e) => Err(HwError::Platform(format!("async ReadFile failed: {e}"))),
    }
}
