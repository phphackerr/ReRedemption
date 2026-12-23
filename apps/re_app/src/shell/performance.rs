//! What the corner of the screen tells about how the game runs.

use re_config::PerformanceDisplay;
use std::collections::VecDeque;
use std::time::Duration;

/// The stretch of play that the average and the slowest frames are taken from, in seconds.
const REMEMBERED: f64 = 60.;
/// How often the numbers change, in seconds.
const REFRESH: f64 = 0.5;
/// Longer than this is no frame: a movie played, or the window was out of sight.
const LONGEST_FRAME: f64 = 2.;

#[derive(Default)]
pub(crate) struct Performance {
    /// How long the latest frames took, in seconds, and all of them together.
    frames: VecDeque<f64>,
    seconds: f64,
    /// The same for those since the numbers last changed.
    fresh_frames: u32,
    fresh_seconds: f64,
    mode: PerformanceDisplay,
    rows: Vec<Vec<String>>,
    /// The processor's work when it was last looked at.
    processor: Option<Work>,
    #[cfg(windows)]
    adapters: Option<usage::Adapters>,
}

impl Performance {
    /// The longest texts that the columns of the full display usually have.
    pub(crate) const WIDEST: &[&str] = &["CPU 00.0%", "VRAM 0000 MB", "AVG 000"];

    pub(crate) fn frame(&mut self, took: Duration) {
        let took = took.as_secs_f64();
        if took > LONGEST_FRAME {
            return;
        }
        self.frames.push_back(took);
        self.seconds += took;
        while self.seconds > REMEMBERED
            && let Some(first) = self.frames.pop_front()
        {
            self.seconds -= first;
        }
        self.fresh_frames += 1;
        self.fresh_seconds += took;
    }

    /// The rows to show. They change twice a second, so that they can be read.
    pub(crate) fn rows(
        &mut self,
        mode: PerformanceDisplay,
        renderer: &mut re_render::SurfaceRenderer,
    ) -> &[Vec<String>] {
        let changed = std::mem::replace(&mut self.mode, mode) != mode;
        if changed {
            renderer.measure_gpu(mode == PerformanceDisplay::Full);
        }
        if changed || self.fresh_seconds >= REFRESH {
            self.rows = match mode {
                PerformanceDisplay::Off => Vec::new(),
                PerformanceDisplay::Fps => vec![vec![format!("{} FPS", number(self.fps()))]],
                PerformanceDisplay::Full => self.full(renderer),
            };
            self.fresh_frames = 0;
            self.fresh_seconds = 0.;
        }
        &self.rows
    }

    fn full(&mut self, renderer: &mut re_render::SurfaceRenderer) -> Vec<Vec<String>> {
        let gpu = renderer.take_average_gpu_ms().and_then(|ms| {
            let frame_ms = 1000. / self.fps()?;
            Some(f64::from(ms) / frame_ms)
        });
        let gpu = gpu.or_else(usage::graphics_load);
        let video_memory = self
            .video_memory()
            .or_else(|| renderer.reserved_video_memory())
            .or_else(usage::graphics_memory);
        let average = fps(self.frames.len(), self.seconds);
        vec![
            vec![
                format!("FPS {}", number(self.fps())),
                format!("0.1% {}", number(slowest_fps(&self.frames))),
                format!("AVG {}", number(average)),
            ],
            vec![
                format!("CPU {}", percent(self.processor_load())),
                format!("RAM {}", megabytes(usage::memory())),
            ],
            vec![
                format!("GPU {}", percent(gpu)),
                format!("VRAM {}", megabytes(video_memory)),
                backend_name(renderer.adapter_info().backend).to_owned(),
            ],
        ]
    }

    /// Of the frames since the numbers last changed, or of all when there are none yet.
    fn fps(&self) -> Option<f64> {
        fps(self.fresh_frames as usize, self.fresh_seconds)
            .or_else(|| fps(self.frames.len(), self.seconds))
    }

    /// The part of the whole processor, all its cores together, that the game has kept busy
    /// since this was last asked.
    fn processor_load(&mut self) -> Option<f64> {
        let now = usage::processor_work()?;
        let last = self.processor.replace(now)?;
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        Some(now.busy_cores_since(last)? / cores as f64)
    }

    #[cfg(windows)]
    fn video_memory(&mut self) -> Option<u64> {
        self.adapters
            .get_or_insert_with(usage::Adapters::open)
            .memory_used()
    }

    #[cfg(not(windows))]
    fn video_memory(&mut self) -> Option<u64> {
        None
    }
}

/// How long the processor has worked for the game, on all cores together, and what its clock
/// said then, both in the same units.
#[derive(Clone, Copy)]
struct Work {
    done: u64,
    clock: u64,
}

impl Work {
    fn busy_cores_since(self, last: Self) -> Option<f64> {
        let passed = self
            .clock
            .checked_sub(last.clock)
            .filter(|&passed| passed > 0)?;
        Some(self.done.saturating_sub(last.done) as f64 / passed as f64)
    }
}

fn fps(frames: usize, seconds: f64) -> Option<f64> {
    (seconds > 0.).then(|| frames as f64 / seconds)
}

/// The frame rate of the slowest thousandth of the frames.
fn slowest_fps(frames: &VecDeque<f64>) -> Option<f64> {
    let count = frames.len().div_ceil(1000);
    if count == 0 {
        return None;
    }
    let mut frames: Vec<_> = frames.iter().copied().collect();
    frames.select_nth_unstable_by(count - 1, |a, b| b.total_cmp(a));
    fps(count, frames[..count].iter().sum())
}

fn number(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| format!("{value:.0}"))
}

fn percent(part: Option<f64>) -> String {
    let Some(part) = part.map(|part| part.clamp(0., 1.) * 100.) else {
        return "-".to_owned();
    };
    // One busy core of many is but a few percent.
    let digits = usize::from(part < 9.95);
    format!("{part:.digits$}%")
}

fn megabytes(bytes: Option<u64>) -> String {
    bytes.map_or_else(|| "-".to_owned(), |bytes| format!("{} MB", bytes >> 20))
}

/// What the game speaks to the graphics card through.
fn backend_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Dx12 => "DX12",
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Gl if cfg!(target_os = "android") => "GLES",
        wgpu::Backend::Gl => "OpenGL",
        wgpu::Backend::Noop | wgpu::Backend::BrowserWebGpu => "-",
    }
}

/// The size of the letters in pixels: that of small print on the system's own screens.
pub(crate) fn letter_size(height: u32, scale_factor: f64) -> u32 {
    const SMALL_PRINT: f64 = 13.;
    let scale = scale_factor.max(f64::from(height) / 1080.).max(1.);
    (SMALL_PRINT * scale).round() as u32
}

/// What the game takes of the computer.
#[cfg(windows)]
mod usage {
    use super::Work;
    use windows_sys::{
        Wdk::Graphics::Direct3D::{
            D3DKMT_ADAPTERINFO, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2,
            D3DKMT_MEMORY_SEGMENT_GROUP_LOCAL, D3DKMT_QUERYVIDEOMEMORYINFO, D3DKMTCloseAdapter,
            D3DKMTEnumAdapters2, D3DKMTQueryVideoMemoryInfo,
        },
        Win32::System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::GetCurrentProcess,
        },
    };

    /// In ticks of the processor. The times that Windows keeps for a program are of no use
    /// here: they miss most of the work of one that rests many times in a second.
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    pub(super) fn processor_work() -> Option<Work> {
        #[cfg(target_arch = "x86")]
        use std::arch::x86::_rdtsc;
        #[cfg(target_arch = "x86_64")]
        use std::arch::x86_64::_rdtsc;
        use windows_sys::Win32::System::WindowsProgramming::QueryProcessCycleTime;

        let mut done = 0;
        // SAFETY: the count is written to, and this process is always there.
        let known = unsafe { QueryProcessCycleTime(GetCurrentProcess(), &mut done) };
        // SAFETY: reading the clock has no conditions.
        let clock = unsafe { _rdtsc() };
        (known != 0).then_some(Work { done, clock })
    }

    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    pub(super) fn processor_work() -> Option<Work> {
        None
    }

    pub(super) fn memory() -> Option<u64> {
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of_val(&counters) as u32;
        // SAFETY: the size given is that of the structure written to.
        let known = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
        (known != 0).then_some(counters.WorkingSetSize as u64)
    }

    pub(super) fn graphics_load() -> Option<f64> {
        None
    }

    pub(super) fn graphics_memory() -> Option<u64> {
        None
    }

    /// The graphics cards of the computer.
    pub(super) struct Adapters(Vec<u32>);

    impl Adapters {
        pub(super) fn open() -> Self {
            const MOST: usize = 16;
            let mut found = [D3DKMT_ADAPTERINFO::default(); MOST];
            let mut list = D3DKMT_ENUMADAPTERS2 {
                NumAdapters: MOST as u32,
                pAdapters: found.as_mut_ptr(),
            };
            // SAFETY: the list has room for as many as it says.
            let result = unsafe { D3DKMTEnumAdapters2(&mut list) };
            let count = if result == 0 { list.NumAdapters } else { 0 };
            let found = found.iter().take(count as usize);
            Self(found.map(|adapter| adapter.hAdapter).collect())
        }

        /// What the game takes of the memory of all of them.
        pub(super) fn memory_used(&self) -> Option<u64> {
            let used = self.0.iter().filter_map(|&adapter| {
                let mut info = D3DKMT_QUERYVIDEOMEMORYINFO {
                    hAdapter: adapter,
                    MemorySegmentGroup: D3DKMT_MEMORY_SEGMENT_GROUP_LOCAL,
                    ..Default::default()
                };
                // SAFETY: the adapter is open, and no process named means this one.
                let result = unsafe { D3DKMTQueryVideoMemoryInfo(&mut info) };
                (result == 0).then_some(info.CurrentUsage)
            });
            used.reduce(|a, b| a + b)
        }
    }

    impl Drop for Adapters {
        fn drop(&mut self) {
            for &adapter in &self.0 {
                // SAFETY: it was opened with the list and is closed once.
                unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: adapter }) };
            }
        }
    }
}

/// What the game takes of the device. Android tells an application only about itself.
#[cfg(any(target_os = "android", target_os = "linux"))]
mod usage {
    use super::Work;
    use std::{fs::read_to_string, sync::LazyLock, time::Instant};

    static BEGINNING: LazyLock<Instant> = LazyLock::new(Instant::now);

    /// In milliseconds.
    pub(super) fn processor_work() -> Option<Work> {
        let beginning = *BEGINNING;
        Some(Work {
            done: super::proc_processor_ms(&read_to_string("/proc/self/stat").ok()?)?,
            clock: beginning.elapsed().as_millis() as u64,
        })
    }

    pub(super) fn memory() -> Option<u64> {
        super::proc_memory(&read_to_string("/proc/self/status").ok()?)
    }

    /// How busy the graphics card has been lately, with everything on the screen and not only
    /// the game. For OpenGL ES, through which the card does not tell its time; only the driver of
    /// Adreno cards lets an application know.
    pub(super) fn graphics_load() -> Option<f64> {
        super::adreno_load(&read_to_string("/sys/class/kgsl/kgsl-3d0/gpubusy").ok()?)
    }

    /// What the driver of an Adreno card has given to the game.
    pub(super) fn graphics_memory() -> Option<u64> {
        super::adreno_memory(&read_to_string("/proc/self/maps").ok()?)
    }
}

#[cfg(not(any(windows, target_os = "android", target_os = "linux")))]
mod usage {
    pub(super) fn processor_work() -> Option<super::Work> {
        None
    }

    pub(super) fn memory() -> Option<u64> {
        None
    }

    pub(super) fn graphics_load() -> Option<f64> {
        None
    }

    pub(super) fn graphics_memory() -> Option<u64> {
        None
    }
}

/// The part of the time that the card was busy, from the busy time and the whole time.
#[cfg(any(test, target_os = "android", target_os = "linux"))]
fn adreno_load(times: &str) -> Option<f64> {
    let mut times = times.split_whitespace().map(str::parse::<u64>);
    let (busy, whole) = (times.next()?.ok()?, times.next()?.ok()?);
    (whole > 0).then(|| busy as f64 / whole as f64)
}

/// The size of all that the card's driver has put into the memory of the program, from
/// `/proc/self/maps`.
#[cfg(any(test, target_os = "android", target_os = "linux"))]
fn adreno_memory(maps: &str) -> Option<u64> {
    let sizes = maps
        .lines()
        .filter(|line| line.ends_with("/dev/kgsl-3d0"))
        .filter_map(|line| {
            let (first, rest) = line.split_once('-')?;
            let end = rest.split_whitespace().next()?;
            let [first, end] = [first, end].map(|place| u64::from_str_radix(place, 16).ok());
            end?.checked_sub(first?)
        });
    sizes.reduce(|a, b| a + b)
}

/// The milliseconds spent in the program and in the system for it, from `/proc/self/stat`.
#[cfg(any(test, target_os = "android", target_os = "linux"))]
fn proc_processor_ms(stat: &str) -> Option<u64> {
    const TICK_MS: u64 = 10;
    // The name, in brackets, may have spaces and brackets of its own.
    let (_, after_name) = stat.rsplit_once(')')?;
    let mut spent = after_name.split_whitespace().skip(11);
    let mut next = || spent.next()?.parse::<u64>().ok();
    Some((next()? + next()?) * TICK_MS)
}

/// The memory really taken, from `/proc/self/status`.
#[cfg(any(test, target_os = "android", target_os = "linux"))]
fn proc_memory(status: &str) -> Option<u64> {
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn the_slowest_thousandth_of_the_frames_counts() {
        let mut performance = Performance::default();
        for _ in 0..1998 {
            performance.frame(Duration::from_millis(10));
        }
        performance.frame(Duration::from_millis(30));
        performance.frame(Duration::from_millis(50));
        // Two of two thousand: 80 ms for both.
        assert_eq!(slowest_fps(&performance.frames).unwrap().round(), 25.);
        let average = fps(performance.frames.len(), performance.seconds);
        assert_eq!(average.unwrap().round(), 100.);
    }

    #[test]
    fn what_is_long_past_and_what_is_no_frame_is_left_out() {
        let mut performance = Performance::default();
        performance.frame(Duration::from_secs(90));
        assert!(performance.frames.is_empty());
        performance.frame(Duration::from_secs(1));
        for _ in 0..61 * 50 {
            performance.frame(Duration::from_millis(20));
        }
        assert!(performance.seconds <= REMEMBERED);
        assert_eq!(slowest_fps(&performance.frames).unwrap().round(), 50.);
    }

    #[test]
    fn android_tells_the_time_and_the_memory_of_the_game() {
        let stat = "4242 (re (app) x) S 1 2 3 4 5 6 7 8 9 10 250 50 0 0 20 0 31 0 1 2 3";
        assert_eq!(proc_processor_ms(stat), Some(3000));
        let status = "Name:\tre_app\nVmPeak:\t  900000 kB\nVmRSS:\t  204800 kB\nThreads:\t31\n";
        assert_eq!(proc_memory(status), Some(200 << 20));
        assert_eq!(adreno_load(" 250000 1000000\n"), Some(0.25));
        assert_eq!(adreno_load("0 0"), None);
        let maps = "\
7000000000-7000100000 rw-s 00001000 00:10 508  /dev/kgsl-3d0
7000100000-7000200000 r-xp 00000000 fd:03 1234 /system/lib64/libc.so
7000200000-7000280000 rw-s 00002000 00:10 508  /dev/kgsl-3d0
";
        assert_eq!(adreno_memory(maps), Some(0x18_0000));
        assert_eq!(adreno_memory(""), None);
    }

    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn this_computer_tells_what_the_game_takes() {
        assert!(usage::memory().unwrap() > 1 << 20);
        let before = usage::processor_work().unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(100) {
            std::hint::spin_loop();
        }
        // This thread has kept its core busy; other tests may have kept others so.
        let busy = usage::processor_work().unwrap().busy_cores_since(before);
        assert!(busy.unwrap() > 0.5, "{busy:?}");
    }

    #[test]
    fn small_parts_are_told_more_exactly() {
        assert_eq!(percent(Some(0.0427)), "4.3%");
        assert_eq!(percent(Some(0.426)), "43%");
        assert_eq!(percent(Some(1.2)), "100%");
        assert_eq!(percent(None), "-");
    }

    #[test]
    fn letters_grow_with_the_screen() {
        assert_eq!(letter_size(720, 1.), 13);
        assert_eq!(letter_size(1080, 1.), 13);
        assert_eq!(letter_size(2160, 1.), 26);
        assert_eq!(letter_size(1080, 2.75), 36);
    }
}
