//! What the parts of a frame cost on the card, measured by leaving them out
//! (`FERVOR_FRAME_LAB=1`, with `FERVOR_CARD_TIMES=1`).
//!
//! The card's time by what ran (`crate::cardzones`) says where the time
//! goes and not why: a draw's stretch is its geometry, its pixels and the
//! state set for it together. With the player standing still, F7 runs each
//! [`Step`] for a few seconds, [`ROUNDS`] times over: the frame as it is,
//! then with one part of it left out or placed elsewhere. The picture is
//! wrong meanwhile. What a step takes less than the whole frame is what the
//! part costs.
//!
//! Each step waits [`SETTLE`] before it is measured, so lists of the step
//! before have landed, and ends with the card's report of that step alone.
//! The run ends with the frame times of all steps ([`summary`]). The card's
//! clocks, power and bus traffic are read meanwhile ([`card`]).
//!
//! Off, every question here is one relaxed load of [`STEP`].

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

/// What is left out of a frame, or done otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Step {
    /// Nothing: no run is on, or the frame as it is.
    Whole = 0,
    /// The title's compute queues' submissions on the graphics host queue.
    OneQueue,
    /// The world's draws with an empty scissor rectangle: no pixels.
    NoPixels,
    /// The world's draws bound and not run.
    NoGeometry,
    /// The world's draws neither bound nor run.
    NoDraws,
    /// The frame as it is, its lists counting what the card's stages ran.
    Counts,
}

/// The steps of a round, in order.
const STEPS: [Step; 6] = [Step::Whole, Step::OneQueue, Step::NoPixels, Step::NoGeometry, Step::NoDraws, Step::Counts];

impl Step {
    fn name(self) -> &'static str {
        match self {
            Step::Whole => "the whole frame",
            Step::OneQueue => "one host queue",
            Step::NoPixels => "the world's draws without pixels",
            Step::NoGeometry => "the world's draws bound and not run",
            Step::NoDraws => "without the world's draws",
            Step::Counts => "the whole frame, its stages counted",
        }
    }
}

/// Rounds of all steps in a run: the scene moves on by itself, and a step
/// is compared over all of them.
const ROUNDS: usize = 3;
/// How long a step runs before it is measured.
const SETTLE: Duration = Duration::from_millis(700);
/// How long it is measured.
const MEASURED: Duration = Duration::from_millis(3000);
/// A draw of at most this many vertices, not indexed, is a pass over the
/// target and not of the world.
const PASS_VERTICES: u32 = 6;

/// The step now on, as [`Step`]'s number.
static STEP: AtomicU8 = AtomicU8::new(Step::Whole as u8);
/// Whether a run is on.
static RUNNING: AtomicBool = AtomicBool::new(false);

fn now_on(step: Step) -> bool {
    STEP.load(Ordering::Relaxed) == step as u8
}

/// Whether this run of the program can be asked for a measuring run.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = fervor_core::switch::on("FERVOR_FRAME_LAB") && crate::cardzones::times();
        if on {
            tracing::info!(
                "frame lab: F7 measures what the parts of a frame cost (about {} s; the picture is wrong meanwhile; \
                 FERVOR_FRAME_LAB=0: not)",
                (SETTLE + MEASURED).as_secs_f64() as usize * STEPS.len() * ROUNDS
            );
        }
        on
    })
}

/// Whether a measuring run is on: the card's report is each step's own.
pub(crate) fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Whether the title's compute queues share the graphics host queue now.
pub(crate) fn one_queue() -> bool {
    now_on(Step::OneQueue)
}

/// Whether lists count what the card's stages run now.
pub(crate) fn counts() -> bool {
    now_on(Step::Counts)
}

/// Whether a draw of `vertices` (`None`: indexed, or a mesh dispatch) is of
/// the world and left out before anything is bound for it.
pub(crate) fn leaves_out(vertices: Option<u32>) -> bool {
    now_on(Step::NoDraws) && of_the_world(vertices)
}

/// What becomes of a draw that is bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Run {
    AsItIs,
    NoPixels,
    Not,
}

/// How a bound draw of `vertices` (as for [`leaves_out`]) runs now.
pub(crate) fn runs(vertices: Option<u32>) -> Run {
    let step = STEP.load(Ordering::Relaxed);
    if step == Step::Whole as u8 || !of_the_world(vertices) {
        Run::AsItIs
    } else if step == Step::NoPixels as u8 {
        Run::NoPixels
    } else if step == Step::NoGeometry as u8 {
        Run::Not
    } else {
        Run::AsItIs
    }
}

fn of_the_world(vertices: Option<u32>) -> bool {
    vertices.is_none_or(|n| n > PASS_VERTICES)
}

/// A measuring run.
struct Lab {
    /// Which of the run's steps is on: round times [`STEPS`] plus step.
    at: usize,
    since: Instant,
    /// Whether the step is past [`SETTLE`].
    measuring: bool,
    /// The last frame's time, while measuring.
    last: Option<Instant>,
    /// Frame times in ms, by step, all rounds together.
    times: [Vec<f64>; STEPS.len()],
}

impl Lab {
    fn new(now: Instant) -> Lab {
        Lab { at: 0, since: now, measuring: false, last: None, times: Default::default() }
    }

    /// At a frame presented at `now`: what is to be done.
    fn frame(&mut self, now: Instant) -> Do {
        let step = self.at % STEPS.len();
        let ran = now.saturating_duration_since(self.since);
        if !self.measuring {
            if ran < SETTLE {
                return Do::Nothing;
            }
            (self.measuring, self.last) = (true, Some(now));
            return Do::Discard;
        }
        if let Some(last) = self.last.replace(now) {
            self.times[step].push(now.saturating_duration_since(last).as_secs_f64() * 1e3);
        }
        if ran < SETTLE + MEASURED {
            return Do::Nothing;
        }
        self.at += 1;
        (self.since, self.measuring, self.last) = (now, false, None);
        let next = (self.at < STEPS.len() * ROUNDS).then(|| STEPS[self.at % STEPS.len()]);
        Do::Report { step: STEPS[step], round: (self.at - 1) / STEPS.len() + 1, next }
    }
}

/// What a frame of a run asks for.
#[derive(Debug, PartialEq, Eq)]
enum Do {
    Nothing,
    /// The step is settled: what was summed before it is let go.
    Discard,
    /// The step was measured; `next`: the one after it, none at the end.
    Report { step: Step, round: usize, next: Option<Step> },
}

static LAB: Mutex<Option<Lab>> = Mutex::new(None);

/// At each frame presented, on the presenting thread, no submission lock
/// held.
pub(crate) fn frame(now: Instant) {
    if !on() {
        return;
    }
    // Taken out while it is worked with: what follows waits for the card.
    let lab = LAB.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some(mut run) = lab else {
        if pressed() {
            keep(Lab::new(now));
            RUNNING.store(true, Ordering::Relaxed);
            card::start();
            tracing::info!("frame lab: measuring run started (stand still until the picture is right again)");
        }
        return;
    };
    match run.frame(now) {
        Do::Nothing => {}
        Do::Discard => {
            crate::cardzones::discard_sums();
            card::take();
        }
        Do::Report { step, round, next } => {
            tracing::info!("frame lab: round {round}, {}: the card: {}", step.name(), card::take());
            crate::cardzones::report();
            let next = next.unwrap_or_else(|| {
                RUNNING.store(false, Ordering::Relaxed);
                tracing::info!("frame lab: done; {}", summary(&run.times));
                Step::Whole
            });
            // A step may place submissions on another queue: what was sent
            // the way of the step before has run when the next one starts.
            crate::host::settle_for_suspend();
            STEP.store(next as u8, Ordering::Relaxed);
        }
    }
    if running() {
        keep(run);
    }
}

fn keep(lab: Lab) {
    *LAB.lock().unwrap_or_else(|e| e.into_inner()) = Some(lab);
}

/// The frame times of the steps, each against the whole frame's.
fn summary(times: &[Vec<f64>; STEPS.len()]) -> String {
    let median = |times: &[f64]| {
        let mut sorted = times.to_vec();
        sorted.sort_by(f64::total_cmp);
        sorted.get(sorted.len() / 2).copied().unwrap_or(0.0)
    };
    let whole = median(&times[0]);
    let steps: Vec<String> = STEPS
        .iter()
        .zip(times)
        .map(|(step, times)| {
            let ms = median(times);
            format!("{} {ms:.2} ({:+.2}, {} frames)", step.name(), ms - whole, times.len())
        })
        .collect();
    format!("median ms a frame (against the whole frame): {}", steps.join("; "))
}

/// A count of what the card's stages run between two places of one list.
pub(crate) struct Counter {
    heap: ID3D12QueryHeap,
    back: ID3D12Resource,
    /// `back`, mapped for as long as it lives.
    at: *const Stages,
}

// SAFETY: the pointer is into a mapped buffer the struct owns.
unsafe impl Send for Counter {}

impl Counter {
    /// `None`, said once: the host counts no mesh stages, or an object was
    /// not made.
    pub(crate) fn new() -> Option<Counter> {
        static SAID: std::sync::Once = std::sync::Once::new();
        let device = &crate::host::host()?.device;
        let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS9::default();
        // SAFETY: a plain query into a struct of its size.
        let asked = unsafe {
            device.CheckFeatureSupport(
                D3D12_FEATURE_D3D12_OPTIONS9,
                (&raw mut options).cast(),
                size_of_val(&options) as u32,
            )
        };
        if asked.is_err() || !options.MeshShaderPipelineStatsSupported.as_bool() {
            SAID.call_once(|| tracing::info!("frame lab: this card does not count its mesh stages (said once)"));
            return None;
        }
        let made = Self::make(device);
        if let Err(error) = &made {
            SAID.call_once(|| tracing::warn!(%error, "frame lab: no counter of the card's stages (said once)"));
        }
        made.ok()
    }

    fn make(device: &ID3D12Device) -> windows::core::Result<Counter> {
        let mut heap: Option<ID3D12QueryHeap> = None;
        let mut back: Option<ID3D12Resource> = None;
        let readback = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: size_of::<Stages>() as u64,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut at = std::ptr::null_mut();
        // SAFETY: plain object creation; a read-back buffer may stay mapped.
        unsafe {
            device.CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_PIPELINE_STATISTICS1, Count: 1, NodeMask: 0 },
                &mut heap,
            )?;
            device.CreateCommittedResource(
                &readback,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut back,
            )?;
            back.as_ref().ok_or_else(windows::core::Error::empty)?.Map(0, None, Some(&mut at))?;
        }
        let (heap, back) = heap.zip(back).ok_or_else(windows::core::Error::empty)?;
        crate::hostmem::committed(crate::hostmem::Pool::Diagnostics, &readback, &back);
        Ok(Counter { heap, back, at: at.cast_const().cast() })
    }

    pub(crate) fn begin(&self, list: &ID3D12GraphicsCommandList) {
        // SAFETY: an open list and a heap of one query.
        unsafe { list.BeginQuery(&self.heap, D3D12_QUERY_TYPE_PIPELINE_STATISTICS1, 0) };
    }

    /// Ends the count begun in `list` and has it read back behind it.
    pub(crate) fn end(&self, list: &ID3D12GraphicsCommandList) {
        // SAFETY: as in `begin`; the buffer has room for the one result.
        unsafe {
            list.EndQuery(&self.heap, D3D12_QUERY_TYPE_PIPELINE_STATISTICS1, 0);
            list.ResolveQueryData(&self.heap, D3D12_QUERY_TYPE_PIPELINE_STATISTICS1, 0, 1, &self.back, 0);
        }
    }

    /// What was counted. For a list whose run is over.
    pub(crate) fn read(&self) -> Stages {
        // SAFETY: the mapped buffer, as large as a `Stages`, which the run
        // filled before it ended.
        unsafe { self.at.read_volatile() }
    }
}

/// What the card's stages ran, as D3D12 counts it.
#[derive(Clone, Copy, Debug, Default)]
#[repr(transparent)]
pub(crate) struct Stages(D3D12_QUERY_DATA_PIPELINE_STATISTICS1);

const _: () = assert!(size_of::<Stages>() == 14 * 8);

impl Stages {
    pub(crate) fn add(&mut self, more: &Stages) {
        let (all, more) = (&mut self.0, &more.0);
        all.VSInvocations += more.VSInvocations;
        all.GSInvocations += more.GSInvocations;
        all.MSInvocations += more.MSInvocations;
        all.MSPrimitives += more.MSPrimitives;
        all.CInvocations += more.CInvocations;
        all.CPrimitives += more.CPrimitives;
        all.PSInvocations += more.PSInvocations;
        all.CSInvocations += more.CSInvocations;
    }

    pub(crate) fn pixels(&self) -> u64 {
        self.0.PSInvocations
    }

    /// The counts a frame over `frames` frames, in thousands.
    pub(crate) fn line(&self, frames: f64) -> String {
        let k = |n: u64| n as f64 / frames / 1e3;
        let s = &self.0;
        format!(
            "thousands a frame: mesh lanes {:.1}, mesh triangles {:.1}, vertex runs {:.1}, geometry runs {:.1}, triangles \
             to the clipper {:.1}, from it {:.1}, pixel runs {:.1}, compute lanes {:.1}",
            k(s.MSInvocations),
            k(s.MSPrimitives),
            k(s.VSInvocations),
            k(s.GSInvocations),
            k(s.CInvocations),
            k(s.CPrimitives),
            k(s.PSInvocations),
            k(s.CSInvocations),
        )
    }
}

/// Whether F7 went down since the last frame, with the game's window in
/// front.
fn pressed() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    static HELD: AtomicBool = AtomicBool::new(false);
    const VK_F7: i32 = 0x76;
    // SAFETY: a plain query of the key's state.
    let held = crate::overlay::perf::in_front() && unsafe { GetAsyncKeyState(VK_F7) } as u16 & 0x8000 != 0;
    !HELD.swap(held, Ordering::Relaxed) && held
}

/// The card's clocks, power and bus traffic during a run, from NVIDIA's
/// management library (`nvml.dll`, part of the driver).
mod card {
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::time::Duration;

    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    use windows::core::{PCSTR, s, w};

    type Device = *mut c_void;
    type Init = unsafe extern "C" fn() -> i32;
    type ByIndex = unsafe extern "C" fn(u32, *mut Device) -> i32;
    type ByKind = unsafe extern "C" fn(Device, u32, *mut u32) -> i32;
    type Read = unsafe extern "C" fn(Device, *mut u32) -> i32;
    type ReadWide = unsafe extern "C" fn(Device, *mut u64) -> i32;

    /// `NVML_CLOCK_GRAPHICS` and `NVML_CLOCK_MEM`.
    const GRAPHICS_CLOCK: u32 = 0;
    const MEMORY_CLOCK: u32 = 2;
    /// `NVML_PCIE_UTIL_TX_BYTES` and `NVML_PCIE_UTIL_RX_BYTES`: from the
    /// card, and to it.
    const SENT: u32 = 0;
    const RECEIVED: u32 = 1;
    /// `NVML_TEMPERATURE_GPU`.
    const CORE: u32 = 0;
    /// The time between two samples. (Each bus reading takes some 20 ms.)
    const EVERY: Duration = Duration::from_millis(200);

    /// The functions read, each as the driver has it.
    struct Nvml {
        device: Device,
        clock: Option<ByKind>,
        bus: Option<ByKind>,
        temperature: Option<ByKind>,
        power: Option<Read>,
        limit: Option<Read>,
        link: Option<Read>,
        width: Option<Read>,
        reasons: Option<ReadWide>,
    }

    /// Sums of the samples since [`take`].
    #[derive(Default)]
    struct Sums {
        samples: u32,
        graphics_mhz: u64,
        memory_mhz: u64,
        milliwatts: u64,
        limit_milliwatts: u32,
        sent_kb: u64,
        received_kb: u64,
        celsius: u32,
        link: u32,
        width: u32,
        reasons: u64,
    }

    static SUMS: Mutex<Option<Sums>> = Mutex::new(None);

    impl Nvml {
        fn open() -> Option<Nvml> {
            // SAFETY: the driver's own library from the system folder; each
            // function is taken by its name with the signature `nvml.h`
            // gives it, and called after `nvmlInit_v2` succeeded. The
            // library stays loaded.
            unsafe {
                let module = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                let find = |name: PCSTR| GetProcAddress(module, name);
                let init: Init = std::mem::transmute(find(s!("nvmlInit_v2"))?);
                let by_index: ByIndex = std::mem::transmute(find(s!("nvmlDeviceGetHandleByIndex_v2"))?);
                let mut device = std::ptr::null_mut();
                if init() != 0 || by_index(0, &mut device) != 0 || device.is_null() {
                    return None;
                }
                let kind = |name| find(name).map(|f| std::mem::transmute::<_, ByKind>(f));
                let read = |name| find(name).map(|f| std::mem::transmute::<_, Read>(f));
                Some(Nvml {
                    device,
                    clock: kind(s!("nvmlDeviceGetClockInfo")),
                    bus: kind(s!("nvmlDeviceGetPcieThroughput")),
                    temperature: kind(s!("nvmlDeviceGetTemperature")),
                    power: read(s!("nvmlDeviceGetPowerUsage")),
                    limit: read(s!("nvmlDeviceGetEnforcedPowerLimit")),
                    link: read(s!("nvmlDeviceGetCurrPcieLinkGeneration")),
                    width: read(s!("nvmlDeviceGetCurrPcieLinkWidth")),
                    reasons: find(s!("nvmlDeviceGetCurrentClocksThrottleReasons"))
                        .map(|f| std::mem::transmute::<_, ReadWide>(f)),
                })
            }
        }

        fn kind(&self, f: Option<ByKind>, kind: u32) -> u32 {
            let mut value = 0;
            // SAFETY: the driver's function, a live device and a u32 to fill.
            f.filter(|f| unsafe { f(self.device, kind, &mut value) } == 0).map_or(0, |_| value)
        }

        fn read(&self, f: Option<Read>) -> u32 {
            let mut value = 0;
            // SAFETY: as in `kind`.
            f.filter(|f| unsafe { f(self.device, &mut value) } == 0).map_or(0, |_| value)
        }

        fn sample(&self) -> Sums {
            let mut reasons = 0;
            // SAFETY: as in `kind`, with a u64 to fill.
            let _ = self.reasons.map(|f| unsafe { f(self.device, &mut reasons) });
            Sums {
                samples: 1,
                graphics_mhz: self.kind(self.clock, GRAPHICS_CLOCK).into(),
                memory_mhz: self.kind(self.clock, MEMORY_CLOCK).into(),
                milliwatts: self.read(self.power).into(),
                limit_milliwatts: self.read(self.limit),
                sent_kb: self.kind(self.bus, SENT).into(),
                received_kb: self.kind(self.bus, RECEIVED).into(),
                celsius: self.kind(self.temperature, CORE),
                link: self.read(self.link),
                width: self.read(self.width),
                reasons,
            }
        }
    }

    impl Sums {
        fn add(&mut self, s: Sums) {
            self.samples += s.samples;
            self.graphics_mhz += s.graphics_mhz;
            self.memory_mhz += s.memory_mhz;
            self.milliwatts += s.milliwatts;
            self.sent_kb += s.sent_kb;
            self.received_kb += s.received_kb;
            self.reasons |= s.reasons;
            (self.limit_milliwatts, self.celsius, self.link, self.width) = (s.limit_milliwatts, s.celsius, s.link, s.width);
        }
    }

    /// Starts reading the card until the run ends.
    pub(super) fn start() {
        *SUMS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Sums::default());
        let started = std::thread::Builder::new().name("fervor-lab-card".into()).spawn(|| {
            let Some(nvml) = Nvml::open() else {
                tracing::info!("frame lab: the card's clocks and power are not read (no nvml.dll that answers)");
                return;
            };
            while super::running() {
                let sample = nvml.sample();
                if let Some(sums) = SUMS.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                    sums.add(sample);
                }
                std::thread::sleep(EVERY);
            }
        });
        if let Err(error) = started {
            tracing::warn!(%error, "frame lab: no thread to read the card's clocks and power");
        }
    }

    /// The averages since the last call, as a line's end.
    pub(super) fn take() -> String {
        let s = SUMS.lock().unwrap_or_else(|e| e.into_inner()).replace(Sums::default()).unwrap_or_default();
        if s.samples == 0 {
            return "clocks not read".to_owned();
        }
        let n = u64::from(s.samples);
        format!(
            "core {} MHz, memory {} MHz, {:.0} W of {:.0} W, {} C, bus generation {} x{}, to the card {} MB/s, from it {} \
             MB/s, held back by {:#x} (nvmlClocksThrottleReasons), {n} samples",
            s.graphics_mhz / n,
            s.memory_mhz / n,
            s.milliwatts as f64 / n as f64 / 1e3,
            f64::from(s.limit_milliwatts) / 1e3,
            s.celsius,
            s.link,
            s.width,
            s.received_kb / n / 1024,
            s.sent_kb / n / 1024,
            s.reasons,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run goes through every step in every round, lets go what was
    /// summed while a step settled, and ends.
    #[test]
    fn a_run_measures_each_step_in_each_round_and_ends() {
        let start = Instant::now();
        let mut lab = Lab::new(start);
        let (mut discards, mut reports) = (0, Vec::new());
        for n in 1..20_000 {
            match lab.frame(start + Duration::from_millis(10 * n)) {
                Do::Nothing => {}
                Do::Discard => discards += 1,
                Do::Report { step, round, next } => {
                    reports.push((step, round));
                    if next.is_none() {
                        break;
                    }
                }
            }
        }
        let wanted: Vec<(Step, usize)> = (1..=ROUNDS).flat_map(|round| STEPS.map(|step| (step, round))).collect();
        assert_eq!(reports, wanted);
        assert_eq!(discards, wanted.len());
        for times in &lab.times {
            assert!(times.len() >= ROUNDS * 290 && times.iter().all(|ms| (ms - 10.0).abs() < 1e-6));
        }
    }

    /// Passes over a target are never left out: what follows them would
    /// read a target nothing filled.
    #[test]
    fn passes_are_not_of_the_world() {
        assert!(!of_the_world(Some(3)));
        assert!(!of_the_world(Some(PASS_VERTICES)));
        assert!(of_the_world(Some(PASS_VERTICES + 1)));
        assert!(of_the_world(None));
    }

    #[test]
    fn the_summary_sets_each_step_against_the_whole_frame() {
        let mut times: [Vec<f64>; STEPS.len()] = Default::default();
        times[0] = vec![30.0, 32.0, 31.0];
        times[1] = vec![28.0, 29.0, 28.5];
        let text = summary(&times);
        assert!(text.contains("the whole frame 31.00 (+0.00, 3 frames)"), "{text}");
        assert!(text.contains("one host queue 28.50 (-2.50, 3 frames)"), "{text}");
    }
}
