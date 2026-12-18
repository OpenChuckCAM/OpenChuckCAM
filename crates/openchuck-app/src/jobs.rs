// SPDX-License-Identifier: AGPL-3.0-or-later
//! The job manager (UI-09, NFR-04): one worker pool, cancellation and progress,
//! and the [`JobLog`] a front end keeps of the jobs it has seen (the Jobs tab
//! of specification section 9; decision record 0117).

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use openchuck_types::job::{CancelToken, JobContext, Progress, ProgressSink};

use crate::{AppError, Event};

/// The total of a run that reports one share of all its work (issue 201):
/// tenths of a per cent. It is the same from the run's first report to its
/// last, so the share shown never starts again at a new stage.
pub const RUN_PROGRESS_TOTAL: u64 = 1000;

/// One share of all a run's work, reported to the run's context as one count
/// out of [`RUN_PROGRESS_TOTAL`] (issue 201). The run divides its work into
/// shares ([`RunProgress::share`]); each passes on the reports of the work it
/// runs as its place in the run. The count never goes back: a report that
/// would move it back is dropped.
pub(crate) struct RunProgress<'a> {
    context: &'a JobContext<'a>,
    /// The count reported last, held while reporting so that reports from
    /// several threads leave in order.
    reached: Mutex<Option<u64>>,
}

impl<'a> RunProgress<'a> {
    /// A run reporting to `context`.
    pub(crate) fn new(context: &'a JobContext<'a>) -> Self {
        Self {
            context,
            reached: Mutex::new(None),
        }
    }

    /// Reports `fraction` (0 to 1) of the run done, in `stage`, unless the
    /// run has reported more already. The first report is always sent, so
    /// the total is known from the start.
    pub(crate) fn reach(&self, stage: &str, fraction: f64) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let count = (fraction.clamp(0.0, 1.0) * RUN_PROGRESS_TOTAL as f64).floor() as u64;
        if let Ok(mut reached) = self.reached.lock()
            && reached.is_none_or(|r| count > r)
        {
            *reached = Some(count);
            self.context.report(stage, count, Some(RUN_PROGRESS_TOTAL));
        }
    }

    /// The share of the run from `from` to `to` (fractions of the run), in
    /// `stage`.
    pub(crate) fn share(&self, stage: &'static str, from: f64, to: f64) -> ProgressShare<'_, 'a> {
        ProgressShare {
            run: self,
            stage,
            from,
            to,
            within: Mutex::new(Within::default()),
        }
    }
}

/// A share of a run's work, as a [`ProgressSink`] for the work done in it.
///
/// The work reports its own stages, each with its own count, and how many
/// stages it has is not known beforehand. Each stage takes half of what is
/// left of the share: the first the first half, the next the next quarter,
/// and so on. A stage's count moves the figure across its part; a stage with
/// no total stays at its start. The figure is rough, but it always moves
/// forward with the work and never reaches the end of the share before the
/// work does.
pub(crate) struct ProgressShare<'r, 'a> {
    run: &'r RunProgress<'a>,
    stage: &'static str,
    from: f64,
    to: f64,
    within: Mutex<Within>,
}

/// Where the work of a share has got to.
#[derive(Default)]
struct Within {
    /// The stage the work reported last.
    stage: Option<String>,
    /// Where that stage starts, as a fraction of the share.
    start: f64,
}

impl ProgressShare<'_, '_> {
    /// Reports the share as done.
    pub(crate) fn finish(&self) {
        self.run.reach(self.stage, self.to);
    }
}

impl ProgressSink for ProgressShare<'_, '_> {
    fn report(&self, progress: Progress) {
        let at = {
            let Ok(mut within) = self.within.lock() else {
                return;
            };
            if within.stage.as_deref() != Some(progress.stage.as_str()) {
                if within.stage.is_some() {
                    within.start += (1.0 - within.start) / 2.0;
                }
                within.stage = Some(progress.stage);
            }
            #[allow(clippy::cast_precision_loss)]
            let done = progress
                .total
                .filter(|t| *t > 0)
                .map_or(0.0, |t| (progress.done as f64 / t as f64).min(1.0));
            within.start + (1.0 - within.start) / 2.0 * done
        };
        self.run
            .reach(self.stage, self.from + (self.to - self.from) * at);
    }
}

/// How many worker threads the pool uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Threads {
    /// One per available core.
    #[default]
    All,
    /// Exactly this many (at least one).
    Exactly(usize),
}

/// Identifies a job on the event stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub u64);

/// Runs jobs on one worker pool. Libraries take a context rather than
/// spawning threads of their own (architecture section 8).
#[derive(Debug)]
pub struct JobManager {
    pool: rayon::ThreadPool,
    next_id: AtomicU64,
    /// The memory a toolpath job may use (issue #847): given to each job
    /// as it starts; `None`, no limit.
    memory: Mutex<Option<crate::memory::JobMemory>>,
    /// The cancel tokens of the jobs still running, so a job can be cancelled
    /// by its ID from a list of jobs (specification section 9, Jobs).
    running: Arc<Mutex<BTreeMap<JobId, CancelToken>>>,
}

/// A running job: wait for it or cancel it.
#[derive(Debug)]
pub struct JobHandle<T> {
    id: JobId,
    name: String,
    cancel: CancelToken,
    result: Receiver<Result<T, AppError>>,
    /// Set once [`JobHandle::try_result`] has handed the result over. The
    /// worker drops its end of the channel only after sending, so the
    /// channel alone would read as still running in between.
    taken: AtomicBool,
}

struct EventProgress {
    job: JobId,
    events: Sender<Event>,
}

impl ProgressSink for EventProgress {
    fn report(&self, progress: Progress) {
        // A closed event stream only means nobody is listening.
        let _ = self.events.send(Event::JobProgress {
            job: self.job,
            progress,
        });
    }
}

impl JobManager {
    /// A manager with a pool of `threads` workers.
    pub fn new(threads: Threads) -> Result<Self, AppError> {
        let count = match threads {
            Threads::All => 0, // rayon picks one per core
            Threads::Exactly(n) => n.max(1),
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(count)
            .thread_name(|i| format!("openchuck-worker-{i}"))
            .build()
            .map_err(|e| AppError::WorkerPool(e.to_string()))?;
        Ok(Self {
            pool,
            next_id: AtomicU64::new(1),
            memory: Mutex::new(None),
            running: Arc::default(),
        })
    }

    /// Sets the memory a toolpath job may use, for the jobs started from
    /// now on (issue #847); `None`, no limit.
    pub fn set_memory(&self, memory: Option<crate::memory::JobMemory>) {
        if let Ok(mut held) = self.memory.lock() {
            *held = memory;
        }
    }

    /// The memory a toolpath job may use, as set.
    pub fn memory(&self) -> Option<crate::memory::JobMemory> {
        self.memory.lock().ok().and_then(|held| *held)
    }

    /// Number of worker threads.
    pub fn threads(&self) -> usize {
        self.pool.current_num_threads()
    }

    /// Runs `work` on the pool. Parallel code inside `work` uses this pool.
    pub fn submit<T, F>(&self, name: &str, events: Sender<Event>, work: F) -> JobHandle<T>
    where
        T: Send + 'static,
        F: FnOnce(&JobContext<'_>) -> Result<T, AppError> + Send + 'static,
    {
        let id = JobId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let cancel = CancelToken::new();
        let (tx, rx) = channel();
        let job_cancel = cancel.clone();
        let job_name = name.to_owned();
        let _ = events.send(Event::JobStarted {
            job: id,
            name: job_name.clone(),
        });
        let handle_name = job_name.clone();
        if let Ok(mut running) = self.running.lock() {
            running.insert(id, cancel.clone());
        }
        let registry = Arc::clone(&self.running);
        let memory = self.memory();
        self.pool.spawn(move || {
            let progress = EventProgress {
                job: id,
                events: events.clone(),
            };
            let context = JobContext::new(&job_cancel, &progress)
                .with_memory(memory.map(|m| openchuck_types::job::MemoryLimit { bytes: m.bytes }));
            // A panic must not abort the application (NFR-07): rayon aborts the
            // process on a panic in a spawned task, so catch it here.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&context)))
                .unwrap_or_else(|_| Err(AppError::JobPanicked(job_name.clone())))
                // A memory stop says where its limit is set.
                .map_err(|e| e.with_memory(memory));
            let error = result.as_ref().err().map(ToString::to_string);
            let cancelled = result.as_ref().err().is_some_and(AppError::is_cancelled);
            if let Ok(mut running) = registry.lock() {
                running.remove(&id);
            }
            let _ = events.send(Event::JobFinished {
                job: id,
                error,
                cancelled,
            });
            let _ = tx.send(result);
        });
        JobHandle {
            id,
            name: handle_name,
            cancel,
            result: rx,
            taken: AtomicBool::new(false),
        }
    }
}

impl JobManager {
    /// Asks the running job `id` to stop, as [`JobHandle::cancel`] does.
    /// Returns false when no such job is running.
    pub fn cancel(&self, id: JobId) -> bool {
        self.running
            .lock()
            .ok()
            .and_then(|running| running.get(&id).map(CancelToken::cancel))
            .is_some()
    }
}

impl<T> JobHandle<T> {
    /// The job's identifier.
    pub fn id(&self) -> JobId {
        self.id
    }

    /// Asks the job to stop. It returns a cancelled error at its next check.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// The result if the job has ended, without waiting; `None` while it
    /// runs. A front end polls this each frame. After it has returned a
    /// result it returns a lost-job error.
    pub fn try_result(&self) -> Option<Result<T, AppError>> {
        if self.taken.load(Ordering::Acquire) {
            return Some(Err(AppError::JobLost(self.name.clone())));
        }
        match self.result.try_recv() {
            Ok(result) => {
                self.taken.store(true, Ordering::Release);
                Some(result)
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Err(AppError::JobLost(self.name.clone())))
            }
        }
    }

    /// The result once the job has ended, waiting at most `timeout` for it;
    /// `None` if it is still running then. A host that shows the job's
    /// progress while it waits gets the result as soon as it is there,
    /// rather than at its next poll. After it has returned a result it
    /// returns a lost-job error, as [`JobHandle::try_result`] does.
    pub fn wait_for(&self, timeout: Duration) -> Option<Result<T, AppError>> {
        if self.taken.load(Ordering::Acquire) {
            return Some(Err(AppError::JobLost(self.name.clone())));
        }
        match self.result.recv_timeout(timeout) {
            Ok(result) => {
                self.taken.store(true, Ordering::Release);
                Some(result)
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                Some(Err(AppError::JobLost(self.name.clone())))
            }
        }
    }

    /// Blocks until the job ends and returns its result.
    pub fn wait(self) -> Result<T, AppError> {
        self.result
            .recv()
            .unwrap_or_else(|_| Err(AppError::JobLost(self.name)))
    }
}

/// How a job the log has seen ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobOutcome {
    /// It finished; the summary, when its owner gave one ("Generated 2,
    /// reused 1", decision record 0030 item 6).
    Done(Option<String>),
    /// It failed, with the message.
    Failed(String),
    /// It was cancelled on request.
    Cancelled,
    /// Not a job but what the user just did ("Saved …", "Opened …",
    /// "Added …"): the label says it all. It is listed with its time, and is
    /// never a message and never counted (decision record 0536 section 8).
    Action,
}

/// One job in a [`JobLog`].
#[derive(Debug, Clone, PartialEq)]
pub struct JobEntry {
    /// The job.
    pub id: JobId,
    /// The name it was submitted under (internal; [`JobEntry::label`] is the
    /// user's wording).
    pub name: String,
    /// What it does, in the user's words ("Generating").
    pub label: String,
    /// When the log first saw it.
    pub started: Instant,
    /// How long it ran, once it has finished.
    pub took: Option<Duration>,
    /// The latest progress it reported.
    pub progress: Option<Progress>,
    /// How it ended; `None` while it runs.
    pub outcome: Option<JobOutcome>,
}

impl JobEntry {
    /// The share done, 0 to 1, when the job reported a total.
    pub fn fraction(&self) -> Option<f32> {
        let p = self.progress.as_ref()?;
        let total = p.total.filter(|t| *t > 0)?;
        #[allow(clippy::cast_precision_loss)]
        let fraction = p.done as f32 / total as f32;
        Some(fraction.clamp(0.0, 1.0))
    }

    /// [`JobEntry::fraction`] at full precision, for the time-left
    /// estimate.
    fn fraction_f64(&self) -> Option<f64> {
        let p = self.progress.as_ref()?;
        let total = p.total.filter(|t| *t > 0)?;
        #[allow(clippy::cast_precision_loss)]
        Some((p.done as f64 / total as f64).clamp(0.0, 1.0))
    }

    /// The whole per cent done, when the job reported a total: rounded
    /// down, so a job reads 100 % only when all its work is done (issue
    /// 201).
    pub fn percent(&self) -> Option<u64> {
        let p = self.progress.as_ref()?;
        let total = p.total.filter(|t| *t > 0)?;
        Some(p.done.min(total) * 100 / total)
    }

    /// Whether the job is still running.
    pub fn is_running(&self) -> bool {
        self.outcome.is_none()
    }
}

/// The jobs a front end shows, folded from the event stream
/// ([`Application::drain_events`](crate::Application::drain_events)): the
/// running ones with their progress, and the latest finished ones with their
/// outcome (UI-09; specification section 9, Jobs; decision record 0117).
///
/// Quick jobs that run while the user points or plays (picking a region, the
/// stock at a move) are not listed: only the jobs [`job_label`] names are.
/// The front end drains the events once per frame and hands them to
/// [`JobLog::update`], so every panel reads progress from the same place.
#[derive(Debug, Default, Clone)]
pub struct JobLog {
    running: Vec<JobEntry>,
    finished: VecDeque<JobEntry>,
    /// Summaries given before their job's finish was read: a job hands its
    /// result over just after it reports finishing, so its owner can see the
    /// result first.
    pending: Vec<(JobId, String)>,
    /// How many of the user's actions have been recorded, for their ids.
    actions: u64,
    /// The time-left estimate of each running job that reports a total.
    time_left: BTreeMap<JobId, TimeLeft>,
}

/// The ids of the user's actions in a [`JobLog`] start here, far above any
/// id the [`JobManager`] gives out, so the two never meet.
const ACTION_IDS: u64 = 1 << 63;

/// How long ago something happened, as the Jobs tab says it: "just now",
/// "3 min ago", "2 h ago" (decision record 0536 section 8). Read from the
/// session's own clock, so it needs no time zone.
pub fn ago(elapsed: Duration) -> String {
    let minutes = elapsed.as_secs() / 60;
    match minutes {
        0 => "just now".to_owned(),
        1..60 => format!("{minutes} min ago"),
        _ => format!("{} h ago", minutes / 60),
    }
}

/// How many finished jobs a [`JobLog`] keeps.
pub const FINISHED_JOBS_KEPT: usize = 20;

/// How long a job runs before its time left is estimated (decision record
/// 0751 step 4): the first seconds say little about the rest.
pub const TIME_LEFT_WARM_UP: Duration = Duration::from_secs(10);

/// How much of a job must be done before its time left is estimated, as a
/// fraction: a figure that has hardly moved gives no rate to go on.
pub const TIME_LEFT_MIN_FRACTION: f64 = 0.02;

/// How long ago progress was made before it counts for less in the pace,
/// seconds: the weight of progress, and of the time it took, falls by a
/// factor of e over this time (it halves in about 42 s). Long enough that
/// the estimate does not jump with each report, short enough that one quick
/// operation stops deciding it within a few minutes of the next (decision
/// record 0751 step 4, retuned on the measured runs).
const TIME_LEFT_SMOOTHING: f64 = 60.0;

/// The least time a job may go without a report before the silence is read
/// as a slower pace, seconds. Reports come in steps, so a short gap is
/// normal: until then the estimate counts down with the clock.
const TIME_LEFT_PAUSE: f64 = 10.0;

/// How many of its usual gaps between reports a job may go without one
/// before the silence is read as a slower pace: a job whose steps are long
/// reports seldom, and that is not a slowdown.
const TIME_LEFT_PAUSE_GAPS: f64 = 2.0;

/// An estimate of the time a running job has left, made by the host from the
/// job's own progress (UI-09, INT-04; decision record 0751 step 4, amending
/// decision 0218): the share left over the job's pace, where the pace is the
/// progress made over the time it took with recent progress counting for
/// more ([`TIME_LEFT_SMOOTHING`]). Between reports it counts down with the
/// clock; a silence longer than [`TIME_LEFT_PAUSE`], or than twice the job's
/// usual gap between reports if that is longer (but never so long that the
/// estimate would count down to nothing first), reads as a slower pace, so
/// it rises while the figure stands still and falls when the work speeds
/// up. It is given only after a warm-up ([`TIME_LEFT_WARM_UP`] and
/// [`TIME_LEFT_MIN_FRACTION`]) and only as an estimate ([`time_left_text`]).
///
/// It is only as even as the progress figure: where one operation fills its
/// share in seconds and the next takes minutes it is off, and it corrects
/// itself as the run goes on (decision record 0751, *Steps 3 to 5 as built*).
///
/// It is display only: it reads the progress a job reports and nothing
/// reads it back, so it never changes what a job makes (GC-07, NFR-06), and
/// the progress figure itself still never goes back.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TimeLeft {
    /// The job's time and the share done at the latest report that moved the
    /// figure.
    latest: Option<(Duration, f64)>,
    /// The progress made so far, each step weighted by how recent it is.
    progress: f64,
    /// The time taken so far, seconds, weighted the same way.
    time: f64,
    /// The gaps between reports that moved the figure, seconds, summed and
    /// weighted by how recent they are, as the time taken is.
    gaps: f64,
    /// The same gaps, each counted by its own length (seconds squared), so
    /// that [`TimeLeft::gap`] is the gap the job is in at a moment taken at
    /// random: a group of reports seconds apart after a long silence counts
    /// as the long silence, not as several short gaps.
    gaps_by_length: f64,
    /// How the progress of the latest report was weighted.
    step_weight: Option<f64>,
    /// The job's time and the estimate shown at the latest report: what the
    /// estimate counts down from until the next one.
    anchor: Option<(Duration, f64)>,
    /// The job's time and the estimate at the latest report whose estimate
    /// was taken as it came (not held back).
    settled: Option<(Duration, f64)>,
    /// How fast the estimate counts down between reports, seconds per
    /// second: how fast it fell from one taken estimate to the next, at most
    /// one (`None` for one).
    rate: Option<f64>,
    /// When a report first lifted the estimate above the one shown, while
    /// that rise is held back.
    rising: Option<Duration>,
}

impl TimeLeft {
    /// Takes a report of `fraction` (0 to 1) done, `elapsed` into the job.
    /// Reports come in order of time; a report that does not move the figure
    /// forward, or a fraction that is not a number, is ignored.
    pub fn observe(&mut self, elapsed: Duration, fraction: f64) {
        if fraction.is_nan() {
            return;
        }
        let fraction = fraction.clamp(0.0, 1.0);
        let (at, before) = self.latest.unwrap_or((Duration::ZERO, 0.0));
        if fraction <= before {
            return;
        }
        let shown = self.shown(elapsed);
        let since = elapsed.saturating_sub(at).as_secs_f64();
        let kept = (-since / TIME_LEFT_SMOOTHING).exp();
        // The step's time, weighted as it went by; its progress is taken as
        // made evenly over that time, so a steady job reads exactly.
        let weighted = TIME_LEFT_SMOOTHING * (1.0 - kept);
        // A report's progress is taken as made over its own gap, weighted as
        // the time is, so a steady job reads exactly whatever its gaps. A
        // report read in the same poll as the one before (no gap) belongs to
        // that report's step and is weighted as it was.
        let evenly = if since > 0.0 {
            weighted / since
        } else {
            self.step_weight.unwrap_or(1.0)
        };
        self.step_weight = Some(evenly);
        self.progress = self.progress * kept + (fraction - before) * evenly;
        self.time = self.time * kept + weighted;
        self.gaps = self.gaps * kept + since;
        self.gaps_by_length = self.gaps_by_length * kept + since * since;
        self.latest = Some((elapsed, fraction));
        // A report that lifts the estimate above the one shown is held back
        // for a pause: the first of a group of passes that finish together
        // carries only its share of the group's progress for the whole gap,
        // and the rest of the group brings it back down within seconds. Only
        // a rise above the last estimate taken that lasts a pause is taken;
        // one that comes through a silence is already shown by the slowed
        // pace. An estimate above the one shown but not above the last one
        // taken only fell more slowly than the clock: it is taken, and the
        // estimate shown counts down from where it is at that slower rate.
        //
        // While the estimate shown counts down from below the report's, the
        // pause is capped by that countdown ([`TimeLeft::parts`]), so the
        // slowed pace takes over before it reaches nothing; a rise held back
        // is then taken once it has lasted that shorter pause.
        let Some((estimate, _, _)) = self.parts(elapsed) else {
            return;
        };
        match (shown, self.settled) {
            (Some(shown), Some((_, taken))) if estimate > shown + 1e-6 => {
                if estimate <= taken {
                    self.settle(elapsed, estimate);
                    self.anchor = Some((elapsed, shown));
                } else {
                    let since_rise = *self.rising.get_or_insert(elapsed);
                    self.anchor = Some((elapsed, shown));
                    let pause = self.parts(elapsed).map_or(0.0, |(_, _, pause)| pause);
                    if elapsed.saturating_sub(since_rise).as_secs_f64() >= pause {
                        self.settle(elapsed, estimate);
                    }
                }
            }
            _ => self.settle(elapsed, estimate),
        }
    }

    /// Takes `estimate` as it came at a report `elapsed` into the job. The
    /// estimate counts down from it, as fast as it fell since the one taken
    /// before, so a job whose estimate runs a little short or long does not
    /// tick up at each report. After a rise it counts down with the clock:
    /// a rise gives no rate to fall at, and the estimate must not stand
    /// still through the next step.
    fn settle(&mut self, elapsed: Duration, estimate: f64) {
        self.rate = match self.settled {
            Some((at, before)) if elapsed > at && estimate <= before => {
                let fell = (before - estimate) / elapsed.saturating_sub(at).as_secs_f64();
                Some(fell.min(1.0))
            }
            _ => None,
        };
        self.settled = Some((elapsed, estimate));
        self.anchor = self.settled;
        self.rising = None;
    }

    /// The job's usual gap between reports that moved the figure, seconds:
    /// the gap it is in at a moment taken at random, with recent gaps
    /// counting for more. Reports that arrive together (in the same poll,
    /// or seconds apart after a long silence) barely move it, so passes on
    /// several threads that finish together count as one long gap; one long
    /// silence widens it for a few minutes, not for good. `None` before the
    /// figure has moved after any time.
    fn gap(&self) -> Option<f64> {
        (self.gaps > 0.0).then(|| self.gaps_by_length / self.gaps)
    }

    /// The estimated time left, `elapsed` into the job; `None` during the
    /// warm-up or before anything is done.
    pub fn at(&self, elapsed: Duration) -> Option<Duration> {
        let (_, fraction) = self.latest?;
        if elapsed < TIME_LEFT_WARM_UP || fraction < TIME_LEFT_MIN_FRACTION {
            return None;
        }
        Duration::try_from_secs_f64(self.shown(elapsed)?).ok()
    }

    /// The estimate shown `elapsed` into the job, seconds, warm-up or not:
    /// counted down from the latest report's, or the slowed pace once a
    /// silence is longer than a pause.
    fn shown(&self, elapsed: Duration) -> Option<f64> {
        let (estimate, slowed, _) = self.parts(elapsed)?;
        let counted = match self.anchor {
            Some((at, shown)) => {
                shown - self.rate.unwrap_or(1.0) * elapsed.saturating_sub(at).as_secs_f64()
            }
            None => estimate,
        };
        Some(counted.max(slowed).max(0.0))
    }

    /// The rule's parts `elapsed` into the job: the estimate at the latest
    /// report, the slowed estimate and the pause, seconds.
    fn parts(&self, elapsed: Duration) -> Option<(f64, f64, f64)> {
        let (at, fraction) = self.latest?;
        if fraction >= 1.0 {
            return Some((0.0, 0.0, 0.0));
        }
        // `progress` is above zero once the figure has moved, as it has here.
        let left = 1.0 - fraction;
        let silent = elapsed.saturating_sub(at).as_secs_f64();
        // At the pace so far, counted down with the clock since the report;
        // or, once the silence is longer than a pause (scaled to the job's
        // usual gap between reports), the pace with the rest of the silence
        // read as time without progress. The two meet at their lowest, above
        // nothing for any pause shorter than the time taken (as weighted)
        // and the time left at the report together. The pause is capped a
        // little short of that ([`TIME_LEFT_PAUSE`] short, or half of it if
        // less), so a job that reported seldom and then goes silent sees the
        // estimate stay above nothing and rise; and a steady job counts its
        // last long step down to a few seconds and rises only by about a
        // sixth of that step, so it keeps saying "under a minute left" for
        // steps of up to about six minutes.
        //
        // Where the estimate shown counts down from below the report's (a
        // rise held back, or an estimate that fell more slowly than the
        // clock) and would reach nothing sooner, it is that countdown that
        // must not reach nothing first: the pause is also capped so that the
        // slowed pace is above nothing by the time the countdown is half
        // run down.
        let at_report = left * self.time / self.progress;
        let room = self.time + at_report;
        let mut pause = TIME_LEFT_PAUSE
            .max(TIME_LEFT_PAUSE_GAPS * self.gap().unwrap_or(0.0))
            .min(room - TIME_LEFT_PAUSE.min(room / 2.0));
        if let Some((anchored, shown)) = self.anchor {
            let rate = self.rate.unwrap_or(1.0);
            if rate > 0.0 {
                let since = at.saturating_sub(anchored).as_secs_f64();
                let countdown = (shown / rate - since).max(0.0);
                if countdown < at_report {
                    pause = pause.min(self.time + countdown / 2.0);
                }
            }
        }
        let slowed = left * (self.time + silent - pause) / self.progress;
        Some((at_report, slowed, pause))
    }
}

/// The time left as the status bar, the Jobs tab and the command line say
/// it: always "about", rounded up, more coarsely the longer it is (whole
/// minutes under 10 min, 5 min steps under an hour, 10 min steps after), so
/// it reads as an estimate and never as a promise (decision record 0751 step
/// 4): "under a minute left", "about 3 min left", "about 25 min left",
/// "about 1 h 20 min left".
pub fn time_left_text(left: Duration) -> String {
    let seconds = left.as_secs_f64();
    if seconds < 60.0 {
        return "under a minute left".to_owned();
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let minutes = (seconds / 60.0).ceil() as u64;
    let step = match minutes {
        ..10 => 1,
        10..60 => 5,
        _ => 10,
    };
    let minutes = minutes.div_ceil(step) * step;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("about {m} min left"),
        (h, 0) => format!("about {h} h left"),
        (h, m) => format!("about {h} h {m} min left"),
    }
}

/// What a time-left estimate is, for a tooltip or a note beside it.
pub const TIME_LEFT_NOTE: &str = "An estimate from the progress so far. It can rise or fall as \
     the work speeds up or slows down, and it changes nothing that is made.";

/// The user's words for a job submitted as `name`, and whether it is kept in
/// the finished list once it ends. `None` for quick jobs the Jobs list leaves
/// out. The project checks run after every edit, so only their failures are
/// kept.
pub fn job_label(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "build scene" => ("Building the view", false),
        "regenerate" => ("Generating", true),
        "simulate" => ("Generating and simulating", true),
        "regenerate all" => ("Regenerating all", true),
        "post" => ("Posting G-code", true),
        "import model" => ("Adding the model", true),
        "check model" => ("Checking the model file", false),
        "inspect model" => ("Checking the model", false),
        "default tabs" => ("Working out the default tabs", false),
        "check workholding" => ("Checking the workholding", false),
        "workholding warnings" => ("Checking selections against the workholding", false),
        "project checks" => ("Checking the project", false),
        "colour by deviation" => ("Colouring by deviation", false),
        "unreachable areas" => ("Finding the unreachable areas on the part", false),
        "prepare playback" => ("Simulating the cut part for playback", false),
        "prepare deviation colours" => ("Preparing deviation colours", false),
        "generate deviation data" => ("Generating deviation data at the cursor", false),
        "stock at deviation point" => ("Showing a deviation point", false),
        "save selection" => ("Saving the selection set", true),
        "edit selection" => ("Changing the selection set", true),
        _ => return None,
    })
}

impl JobLog {
    /// Folds `events` into the log.
    pub fn update(&mut self, events: impl IntoIterator<Item = Event>) {
        self.update_at(events, Instant::now());
    }

    /// [`JobLog::update`] with the events read at `now`, for a host that
    /// keeps its own clock (or a test that steps one).
    pub fn update_at(&mut self, events: impl IntoIterator<Item = Event>, now: Instant) {
        for event in events {
            match event {
                Event::JobStarted { job, name } => {
                    if let Some((label, _)) = job_label(&name) {
                        self.running.push(JobEntry {
                            id: job,
                            label: label.to_owned(),
                            name,
                            started: now,
                            took: None,
                            progress: None,
                            outcome: None,
                        });
                    }
                }
                Event::JobProgress { job, progress } => {
                    if let Some(entry) = self.running.iter_mut().find(|e| e.id == job) {
                        entry.progress = Some(progress);
                        if let Some(fraction) = entry.fraction_f64() {
                            self.time_left
                                .entry(job)
                                .or_default()
                                .observe(now.saturating_duration_since(entry.started), fraction);
                        }
                    }
                }
                Event::JobFinished {
                    job,
                    error,
                    cancelled,
                } => {
                    let Some(index) = self.running.iter().position(|e| e.id == job) else {
                        continue;
                    };
                    let mut entry = self.running.remove(index);
                    // A job that has ended, done, failed or cancelled, has
                    // no time left to estimate.
                    self.time_left.remove(&job);
                    entry.took = Some(now.saturating_duration_since(entry.started));
                    let failed = error.is_some() && !cancelled;
                    let summary = self
                        .pending
                        .iter()
                        .position(|(id, _)| *id == job)
                        .map(|i| self.pending.remove(i).1);
                    entry.outcome = Some(match error {
                        _ if cancelled => JobOutcome::Cancelled,
                        Some(e) => JobOutcome::Failed(e),
                        None => JobOutcome::Done(summary),
                    });
                    let kept = job_label(&entry.name).is_some_and(|(_, kept)| kept);
                    if kept || failed {
                        self.finished.push_front(entry);
                        self.finished.truncate(FINISHED_JOBS_KEPT);
                    } else if !cancelled {
                        // A job that is not kept clears the failures of
                        // earlier runs of its kind by succeeding.
                        let name = entry.name;
                        self.finished.retain(|e| e.name != name);
                    }
                }
            }
        }
    }

    /// Lists what the user just did ("Saved …", "Opened …", "Added …",
    /// "Copied 2 models into the project folder") as a finished entry with
    /// its time. It is not a message: Messages never shows it and no count
    /// includes it (decision record 0536 section 8, the owner's answer of
    /// 8 Nov 2026; specification section 9, Jobs).
    pub fn record(&mut self, text: &str) {
        self.record_at(text, Instant::now());
    }

    fn record_at(&mut self, text: &str, now: Instant) {
        self.actions += 1;
        self.finished.push_front(JobEntry {
            id: JobId(ACTION_IDS + self.actions),
            name: String::new(),
            label: text.to_owned(),
            started: now,
            took: None,
            progress: None,
            outcome: Some(JobOutcome::Action),
        });
        self.finished.truncate(FINISHED_JOBS_KEPT);
    }

    /// The running jobs, oldest first.
    pub fn running(&self) -> &[JobEntry] {
        &self.running
    }

    /// The finished jobs kept, newest first.
    pub fn finished(&self) -> impl Iterator<Item = &JobEntry> {
        self.finished.iter()
    }

    /// The job `id`, running or finished, if the log has it.
    pub fn get(&self, id: JobId) -> Option<&JobEntry> {
        self.running
            .iter()
            .chain(self.finished.iter())
            .find(|e| e.id == id)
    }

    /// The estimated time the running job `id` has left (decision record
    /// 0751 step 4); `None` during its warm-up, for a job that reports no
    /// total, and once it has ended (done, failed or cancelled).
    pub fn time_left(&self, id: JobId) -> Option<Duration> {
        self.time_left_at(id, Instant::now())
    }

    /// [`JobLog::time_left`] at `now`, on the clock the events were read
    /// on ([`JobLog::update_at`]).
    pub fn time_left_at(&self, id: JobId, now: Instant) -> Option<Duration> {
        let entry = self.running.iter().find(|e| e.id == id)?;
        // A stage that reports no total (checking a mesh) gives nothing to
        // estimate from: the estimate of the stage before is not shown
        // through it. A silence keeps the last report, so it still counts
        // down while that has a total.
        if !entry
            .progress
            .as_ref()
            .is_some_and(|p| p.total.is_some_and(|t| t > 0))
        {
            return None;
        }
        self.time_left
            .get(&id)?
            .at(now.saturating_duration_since(entry.started))
    }

    /// [`JobLog::time_left`] in words: "about 3 min left".
    pub fn time_left_text(&self, id: JobId) -> Option<String> {
        self.time_left(id).map(time_left_text)
    }

    /// Gives the finished job `id` the summary its owner worked out from the
    /// result ("Generated 2, reused 1").
    pub fn set_summary(&mut self, id: JobId, summary: String) {
        if let Some(entry) = self.finished.iter_mut().find(|e| e.id == id) {
            entry.outcome = Some(JobOutcome::Done(Some(summary)));
        } else {
            // Running, or not read yet: a fast job can start and finish
            // between two frames. The finish takes the summary.
            self.pending.push((id, summary));
            if self.pending.len() > FINISHED_JOBS_KEPT {
                self.pending.remove(0);
            }
        }
    }

    /// The latest failure of a job submitted as `name`, unless a later job of
    /// that name finished without failing (a failure clears when a later run
    /// succeeds; specification section 9, "Clearing").
    pub fn latest_failure(&self, name: &str) -> Option<&JobEntry> {
        self.finished
            .iter()
            .find(|e| e.name == name && !matches!(e.outcome, Some(JobOutcome::Cancelled)))
            .filter(|e| matches!(e.outcome, Some(JobOutcome::Failed(_))))
    }

    /// Forgets every job, for a project that was closed.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]
    use super::*;

    #[test]
    fn req_nfr_04_polling_never_waits_for_a_running_job() {
        // The job is held on a gate the test opens only after polling, so it
        // is certainly running throughout. A poll that waited for it would
        // never return; the polling runs on its own thread so that this
        // reads as a failure at the deadline rather than a hung test.
        use std::time::{Duration, Instant};
        let manager = JobManager::new(Threads::Exactly(2)).unwrap();
        let (events, events_rx) = channel();
        let (open, gate) = channel::<()>();
        let handle = manager.submit("held", events, move |context| {
            context.report("held", 0, Some(1));
            gate.recv().ok();
            Ok(7)
        });
        let (done, polled) = channel();
        std::thread::spawn(move || {
            let mut seen = 0;
            for _ in 0..1000 {
                assert!(handle.try_result().is_none());
                seen += events_rx.try_iter().count();
            }
            done.send((handle, seen, events_rx)).unwrap();
        });
        let (handle, mut seen, events_rx) = polled
            .recv_timeout(Duration::from_secs(60))
            .expect("a poll waited for the running job");
        open.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        let result = loop {
            if let Some(result) = handle.try_result() {
                break result;
            }
            assert!(Instant::now() < deadline, "the released job never ended");
            std::thread::yield_now();
        };
        assert_eq!(result.unwrap(), 7);
        seen += events_rx.try_iter().count();
        // Started, the progress report and finished.
        assert_eq!(seen, 3);
    }

    #[test]
    fn req_nfr_04_a_polled_result_is_handed_over_once_with_no_gap() {
        // The worker sends the result and drops its end of the channel a
        // moment later; a poll in between must not read as "still running"
        // (`try_result` documents a lost-job error once the result is taken).
        let manager = JobManager::new(Threads::Exactly(2)).unwrap();
        let (events, _rx) = channel();
        for i in 0..2000 {
            let handle = manager.submit("quick", events.clone(), move |_| Ok(i));
            let result = loop {
                if let Some(result) = handle.try_result() {
                    break result;
                }
                std::hint::spin_loop();
            };
            assert_eq!(result.unwrap(), i);
            match handle.try_result() {
                Some(Err(AppError::JobLost(_))) => {}
                other => panic!("run {i}: a second poll gave {other:?}"),
            }
        }
    }

    /// A host that shows progress while it waits gets the result as soon as
    /// the job ends, not at its next poll, and a second call says the
    /// result was handed over already.
    #[test]
    fn req_nfr_04_wait_for_hands_the_result_over_as_soon_as_it_is_there() {
        let manager = JobManager::new(Threads::Exactly(1)).unwrap();
        let (events, _rx) = channel();
        let (open, gate) = channel::<()>();
        let handle = manager.submit("held", events, move |_| {
            gate.recv().ok();
            Ok(5)
        });
        assert!(handle.wait_for(Duration::from_millis(20)).is_none());
        open.send(()).unwrap();
        // Released, it comes back well within a long timeout.
        let started = Instant::now();
        let result = handle.wait_for(Duration::from_secs(60)).unwrap();
        assert_eq!(result.unwrap(), 5);
        assert!(started.elapsed() < Duration::from_secs(30));
        assert!(matches!(
            handle.wait_for(Duration::from_millis(1)),
            Some(Err(AppError::JobLost(_)))
        ));
    }

    fn started(job: u64, name: &str) -> Event {
        Event::JobStarted {
            job: JobId(job),
            name: name.to_owned(),
        }
    }

    fn finished(job: u64, error: Option<&str>, cancelled: bool) -> Event {
        Event::JobFinished {
            job: JobId(job),
            error: error.map(str::to_owned),
            cancelled,
        }
    }

    #[test]
    fn req_ui_09_the_job_log_lists_running_and_finished_jobs() {
        let mut log = JobLog::default();
        let t0 = Instant::now();
        log.update_at(
            [
                started(1, "regenerate"),
                started(2, "stock at move"),
                Event::JobProgress {
                    job: JobId(1),
                    progress: Progress {
                        stage: "regenerate".into(),
                        done: 1,
                        total: Some(4),
                    },
                },
            ],
            t0,
        );
        // Quick jobs are not listed.
        assert_eq!(log.running().len(), 1);
        let entry = log.get(JobId(1)).unwrap();
        assert_eq!(entry.label, "Generating");
        assert_eq!(entry.fraction(), Some(0.25));
        assert_eq!(entry.percent(), Some(25));
        assert!(entry.is_running());
        // The owner may see the result before the log reads the finish.
        log.set_summary(JobId(1), "Generated 2, reused 1".into());
        log.update_at([finished(1, None, false)], t0 + Duration::from_secs(3));
        assert!(log.running().is_empty());
        let done = log.finished().next().unwrap();
        assert_eq!(done.took, Some(Duration::from_secs(3)));
        assert_eq!(
            done.outcome,
            Some(JobOutcome::Done(Some("Generated 2, reused 1".into())))
        );
    }

    /// What the user just did ("Saved …", "Opened …") is a finished entry in
    /// the Jobs tab with its time, never a message (decision record 0536
    /// section 8, the owner's answer of 8 Nov 2026).
    #[test]
    fn req_ui_09_what_the_user_did_is_a_finished_jobs_entry_with_its_time() {
        let mut log = JobLog::default();
        let t0 = Instant::now();
        log.update_at([started(1, "regenerate"), finished(1, None, false)], t0);
        log.record_at("Saved /parts/bracket", t0 + Duration::from_secs(2));
        log.record_at("Opened /parts/bracket", t0 + Duration::from_secs(3));
        let entries: Vec<_> = log.finished().collect();
        assert_eq!(entries.len(), 3);
        // Newest first, finished, with the user's words and no job of the
        // manager behind it.
        assert_eq!(entries[0].label, "Opened /parts/bracket");
        assert_eq!(entries[0].outcome, Some(JobOutcome::Action));
        assert!(!entries[0].is_running());
        assert_eq!(entries[0].started, t0 + Duration::from_secs(3));
        assert_eq!(entries[1].label, "Saved /parts/bracket");
        // Its id never meets one the manager gives out, and is its own.
        assert_ne!(entries[0].id, entries[1].id);
        assert_ne!(entries[1].id, JobId(1));
        assert!(log.running().is_empty());
        // It is no failure, so it clears none and reports none.
        assert!(log.latest_failure("regenerate").is_none());
        // The finished list stays bounded.
        for i in 0..2 * FINISHED_JOBS_KEPT {
            log.record_at(&format!("Added model {i}"), t0);
        }
        assert_eq!(log.finished().count(), FINISHED_JOBS_KEPT);
    }

    #[test]
    fn req_ui_09_the_time_of_what_the_user_did_reads_as_how_long_ago() {
        assert_eq!(ago(Duration::from_secs(0)), "just now");
        assert_eq!(ago(Duration::from_secs(59)), "just now");
        assert_eq!(ago(Duration::from_secs(60)), "1 min ago");
        assert_eq!(ago(Duration::from_secs(150)), "2 min ago");
        assert_eq!(ago(Duration::from_secs(3599)), "59 min ago");
        assert_eq!(ago(Duration::from_secs(3600)), "1 h ago");
        assert_eq!(ago(Duration::from_secs(5 * 3600 + 59)), "5 h ago");
    }

    /// A fast job can start, finish and hand over its result between two
    /// frames: its owner then gives the summary before the log has read
    /// either event, and the summary must not be lost.
    #[test]
    fn req_ui_09_a_summary_given_before_the_log_reads_the_job_is_kept() {
        let mut log = JobLog::default();
        let t0 = Instant::now();
        log.set_summary(JobId(1), "Generated 1".into());
        log.update_at(
            [started(1, "regenerate"), finished(1, None, false)],
            t0 + Duration::from_secs(1),
        );
        assert_eq!(
            log.finished().next().unwrap().outcome,
            Some(JobOutcome::Done(Some("Generated 1".into())))
        );
    }

    #[test]
    fn req_ui_12_a_job_failure_clears_when_a_later_run_succeeds() {
        let mut log = JobLog::default();
        log.update([
            started(1, "build scene"),
            finished(1, Some("bad mesh"), false),
        ]);
        assert!(log.latest_failure("build scene").is_some());
        // A cancelled run neither fails nor clears the failure.
        log.update([
            started(2, "build scene"),
            finished(2, Some("cancelled"), true),
        ]);
        assert!(log.latest_failure("build scene").is_some());
        // A successful build is not listed, but it clears the failure.
        log.update([started(3, "build scene"), finished(3, None, false)]);
        assert!(log.latest_failure("build scene").is_none());
        log.update([started(6, "regenerate"), finished(6, None, false)]);
        assert!(log.latest_failure("regenerate").is_none());
        log.update([
            started(4, "regenerate"),
            finished(4, Some("no tool"), false),
        ]);
        assert!(log.latest_failure("regenerate").is_some());
        log.update([started(5, "regenerate"), finished(5, None, false)]);
        assert!(log.latest_failure("regenerate").is_none());
        log.clear();
        assert_eq!(log.finished().count(), 0);
    }

    #[test]
    fn req_ui_09_a_job_is_cancelled_by_its_id() {
        let manager = JobManager::new(Threads::Exactly(1)).unwrap();
        let (events, rx) = channel();
        let handle = manager.submit("regenerate", events, |context| {
            loop {
                context.check_cancelled()?;
                std::thread::yield_now();
            }
        });
        assert!(manager.cancel(handle.id()));
        let result: Result<(), AppError> = handle.wait();
        assert!(result.unwrap_err().is_cancelled());
        let finished = rx
            .iter()
            .find(|e| matches!(e, Event::JobFinished { .. }))
            .unwrap();
        assert!(matches!(
            finished,
            Event::JobFinished {
                cancelled: true,
                ..
            }
        ));
        assert!(!manager.cancel(JobId(999)));
    }

    /// Keeps every count reported.
    #[derive(Default)]
    struct Counts(Mutex<Vec<(String, u64, Option<u64>)>>);

    impl ProgressSink for Counts {
        fn report(&self, p: Progress) {
            self.0.lock().unwrap().push((p.stage, p.done, p.total));
        }
    }

    fn report(sink: &dyn ProgressSink, stage: &str, done: u64, total: Option<u64>) {
        sink.report(Progress {
            stage: stage.to_owned(),
            done,
            total,
        });
    }

    #[test]
    fn req_ui_09_a_share_moves_forward_through_stages_it_cannot_count_and_never_back() {
        // Issue 201: a run's work reports stages whose number is not known,
        // each with its own count. The run shows one figure out of one total,
        // which moves with the work and never goes back.
        let counts = Counts::default();
        let cancel = CancelToken::new();
        let context = JobContext::new(&cancel, &counts);
        let run = RunProgress::new(&context);
        run.reach("run", 0.0);
        let share = run.share("run", 0.5, 1.0);
        report(&share, "first", 0, Some(10));
        report(&share, "first", 10, Some(10));
        // A stage's count that goes back, and one that is over its total,
        // move nothing back or past the stage.
        report(&share, "first", 3, Some(10));
        report(&share, "first", 20, Some(10));
        report(&share, "second", 0, None);
        report(&share, "second", 1, Some(2));
        report(&share, "third", 1, Some(1));
        share.finish();
        // Reported again at the same place: nothing new is sent.
        run.reach("run", 1.0);
        let counts = counts.0.into_inner().unwrap();
        let done: Vec<u64> = counts.iter().map(|c| c.1).collect();
        // The share is the second half: the first stage takes its first
        // half (500 to 750), the second the next quarter (750 to 875), and
        // so on, up to the end of the share only when it is done.
        assert_eq!(done, [0, 500, 750, 812, 937, 1000]);
        assert!(
            counts
                .iter()
                .all(|c| c.0 == "run" && c.2 == Some(RUN_PROGRESS_TOTAL))
        );
    }

    #[test]
    fn req_ui_09_reports_from_many_threads_leave_in_order() {
        // The passes of a strategy report from several threads at once
        // (decision 0195): the figure sent never goes back.
        let counts = Counts::default();
        let cancel = CancelToken::new();
        let context = JobContext::new(&cancel, &counts);
        let run = RunProgress::new(&context);
        let share = run.share("run", 0.0, 1.0);
        std::thread::scope(|scope| {
            for t in 0..4 {
                let share = &share;
                scope.spawn(move || {
                    for i in 0..250 {
                        report(share, "passes", t * 250 + i, Some(1000));
                    }
                });
            }
        });
        let counts = counts.0.into_inner().unwrap();
        assert!(counts.windows(2).all(|w| w[0].1 < w[1].1), "{counts:?}");
    }

    #[test]
    fn req_ui_09_a_job_reads_100_per_cent_only_when_done() {
        // Issue 201: the percentage is rounded down, so 99.9 % is not shown
        // as done while the last of the work runs.
        let entry = |done, total| JobEntry {
            id: JobId(1),
            name: "regenerate".into(),
            label: "Generating".into(),
            started: Instant::now(),
            took: None,
            progress: Some(Progress {
                stage: "regenerate".into(),
                done,
                total,
            }),
            outcome: None,
        };
        assert_eq!(entry(999, Some(RUN_PROGRESS_TOTAL)).percent(), Some(99));
        assert_eq!(entry(1000, Some(RUN_PROGRESS_TOTAL)).percent(), Some(100));
        assert_eq!(entry(5, Some(0)).percent(), None);
        assert_eq!(entry(5, None).percent(), None);
    }

    /// A job of `total` seconds that runs at a steady rate, reported every
    /// half second up to `until`.
    fn steady(estimate: &mut TimeLeft, total: f64, until: f64) {
        let mut t = 0.5;
        while t <= until {
            estimate.observe(Duration::from_secs_f64(t), t / total);
            t += 0.5;
        }
    }

    fn secs(d: Option<Duration>) -> f64 {
        d.map(|d| d.as_secs_f64()).unwrap()
    }

    /// Decision record 0751 step 4: the first seconds say little about the
    /// rest, so there is no estimate before the warm-up, or before the
    /// figure has moved enough to give a rate.
    #[test]
    fn req_ui_09_no_time_left_before_the_warm_up() {
        let mut estimate = TimeLeft::default();
        assert_eq!(estimate.at(Duration::from_secs(10)), None, "no report yet");
        steady(&mut estimate, 40.0, 9.5);
        // A quarter done after 9.5 s, but within the warm-up.
        assert_eq!(estimate.at(Duration::from_millis(9900)), None);
        assert!(estimate.at(TIME_LEFT_WARM_UP).is_some());
        // Past the warm-up, but hardly anything done: a steady job of
        // 1000 s reaches the least share at 20 s.
        let mut slow = TimeLeft::default();
        steady(&mut slow, 1000.0, 19.5);
        assert_eq!(slow.at(Duration::from_secs_f64(19.5)), None);
        steady(&mut slow, 1000.0, 20.0);
        assert!(slow.at(Duration::from_secs(20)).is_some());
        // Nothing done gives no rate at all.
        let mut idle = TimeLeft::default();
        idle.observe(Duration::from_secs(30), 0.0);
        assert_eq!(idle.at(Duration::from_secs(30)), None);
        idle.observe(Duration::from_secs(31), f64::NAN);
        assert_eq!(idle.at(Duration::from_secs(31)), None);
    }

    /// A job that runs at a steady rate is estimated to the second: the
    /// estimate counts down with the clock between reports.
    #[test]
    fn req_ui_09_the_time_left_converges_on_a_steady_job() {
        let mut estimate = TimeLeft::default();
        steady(&mut estimate, 100.0, 30.0);
        let left = secs(estimate.at(Duration::from_secs(30)));
        assert!((left - 70.0).abs() < 0.01, "{left}");
        // Between reports it counts down.
        let later = secs(estimate.at(Duration::from_millis(30_400)));
        assert!((later - 69.6).abs() < 0.2, "{later}");
        steady(&mut estimate, 100.0, 99.5);
        let left = secs(estimate.at(Duration::from_secs_f64(99.5)));
        assert!((left - 0.5).abs() < 0.01, "{left}");
        // Done reads as nothing left.
        estimate.observe(Duration::from_secs(100), 1.0);
        assert_eq!(estimate.at(Duration::from_secs(100)), Some(Duration::ZERO));
    }

    /// The estimate may rise when the work slows down or stands still, and
    /// falls again when it speeds up.
    #[test]
    fn req_ui_09_the_time_left_rises_on_a_slowdown() {
        let mut estimate = TimeLeft::default();
        steady(&mut estimate, 100.0, 30.0);
        let before = secs(estimate.at(Duration::from_secs(30)));
        // From 30 s the rest runs at a quarter of the rate.
        let mut t = 30.5;
        while t <= 50.0 {
            estimate.observe(Duration::from_secs_f64(t), 0.3 + (t - 30.0) / 400.0);
            t += 0.5;
        }
        let slowed = secs(estimate.at(Duration::from_secs(50)));
        assert!(slowed > before, "{slowed} after {before}");
        // A pause: no report for 3 s. Reports come in steps, so a short gap
        // is normal and the estimate counts down with the clock.
        let mut paused = TimeLeft::default();
        steady(&mut paused, 100.0, 30.0);
        let at_pause = secs(paused.at(Duration::from_secs(30)));
        let after = secs(paused.at(Duration::from_secs(33)));
        assert!(
            (after - (at_pause - 3.0)).abs() < 1e-6,
            "{after} 3 s after {at_pause}"
        );
        // A stall of a minute: the estimate rises.
        let stalled = secs(paused.at(Duration::from_secs(90)));
        assert!(
            stalled > at_pause,
            "{stalled} after a stall from {at_pause}"
        );
        // It speeds up again: the estimate falls.
        let mut t = 90.5;
        while t <= 120.0 {
            paused.observe(Duration::from_secs_f64(t), 0.3 + (t - 90.0) / 50.0);
            t += 0.5;
        }
        assert!(secs(paused.at(Duration::from_secs(120))) < stalled);
    }

    /// The pace counts recent progress for more (decision record 0751 step
    /// 4, retuned on the measured runs): on a long job a quick first
    /// operation stops deciding the estimate once the slow one has run for a
    /// few minutes, where the pace over the whole run would still give half
    /// the time.
    #[test]
    fn req_ui_09_a_quick_first_operation_stops_deciding_the_estimate() {
        let mut estimate = TimeLeft::default();
        // A quarter of the figure in 60 s, the rest over 3240 s.
        let figure = |t: f64| {
            if t <= 60.0 {
                0.25 * t / 60.0
            } else {
                0.25 + 0.75 * (t - 60.0) / 3240.0
            }
        };
        let mut t = 1.0;
        while t <= 960.0 {
            estimate.observe(Duration::from_secs_f64(t), figure(t));
            t += 1.0;
        }
        let truth = 3300.0 - 960.0;
        let left = secs(estimate.at(Duration::from_secs(960)));
        assert!((left / truth - 1.0).abs() < 0.05, "{left} for {truth}");
        let whole_run = 960.0 * (1.0 - figure(960.0)) / figure(960.0);
        assert!(whole_run < 0.5 * truth, "{whole_run}");
    }

    /// Reports come in steps. Between steps a little apart the estimate of a
    /// steady job counts down with the clock and never jumps up, so the
    /// words do not flicker.
    #[test]
    fn req_ui_09_the_time_left_counts_down_between_steps() {
        let mut estimate = TimeLeft::default();
        let mut shown = Vec::new();
        for s in 1..=600_u32 {
            if s % 8 == 0 {
                estimate.observe(Duration::from_secs(s.into()), f64::from(s) / 3600.0);
            }
            if let Some(left) = estimate.at(Duration::from_secs(s.into())) {
                shown.push(left.as_secs_f64());
            }
        }
        // Shown once 2 % is done, at 72 s.
        assert_eq!(shown.len(), 529);
        assert!(
            shown.windows(2).all(|w| w[1] <= w[0] + 1e-6),
            "rose between steps"
        );
        assert!((shown.last().copied().unwrap() - 3000.0).abs() < 0.01);
    }

    /// A job whose steps are long reports seldom, and that is not a
    /// slowdown: the silence allowed before the estimate rises scales with
    /// the job's usual gap between reports. A steady two-hour job reporting
    /// every 20 s counts down steadily at an hour left, with no swing.
    #[test]
    fn req_ui_09_a_job_that_reports_seldom_counts_down_without_a_swing() {
        let mut estimate = TimeLeft::default();
        let mut shown = Vec::new();
        for s in 1..=4200_u32 {
            if s % 20 == 0 {
                estimate.observe(Duration::from_secs(s.into()), f64::from(s) / 7200.0);
            }
            if s >= 3600 {
                shown.push(secs(estimate.at(Duration::from_secs(s.into()))));
            }
        }
        assert!(
            shown.windows(2).all(|w| w[1] <= w[0] + 1e-6),
            "rose between reports"
        );
        // Exact at each report, so never more than a gap off.
        for (i, left) in shown.iter().enumerate() {
            let truth = 3600.0 - i as f64;
            assert!((left - truth).abs() <= 20.0, "{left} for {truth}");
        }
        // A real stand-still still reads as a slowdown once it is longer than
        // twice the usual gap.
        let at_end = secs(estimate.at(Duration::from_secs(4200)));
        let stalled = secs(estimate.at(Duration::from_secs(4400)));
        assert!(stalled > at_end, "{stalled} after a stall from {at_end}");
    }

    /// Reports a host reads in the same poll arrive together. A job whose
    /// four passes finish together every 20 s sends four reports at once:
    /// they count as one gap of 20 s, not as one of 20 s and three of none,
    /// and their progress is spread over those 20 s, so the steady job still
    /// counts down with no swing and reads the right pace.
    #[test]
    fn req_ui_09_reports_that_arrive_together_count_as_one_gap() {
        let mut estimate = TimeLeft::default();
        let mut shown = Vec::new();
        for s in 1..=4200_u32 {
            if s % 20 == 0 {
                let before = f64::from(s - 20) / 7200.0;
                for pass in 1..=4_u32 {
                    let fraction = before + f64::from(pass) * 5.0 / 7200.0;
                    estimate.observe(Duration::from_secs(s.into()), fraction);
                }
            }
            if s >= 3600 {
                shown.push(secs(estimate.at(Duration::from_secs(s.into()))));
            }
        }
        let gap = estimate.gap().unwrap();
        assert!((gap - 20.0).abs() < 1e-6, "usual gap {gap}");
        assert!(
            shown.windows(2).all(|w| w[1] <= w[0] + 1e-6),
            "rose between bursts"
        );
        for (i, left) in shown.iter().enumerate() {
            let truth = 3600.0 - i as f64;
            assert!((left - truth).abs() <= 20.0, "{left} for {truth}");
        }
    }

    /// A steady two-hour job whose four passes end `spread` seconds apart,
    /// a group every 20 s, each report read when it comes. Returns the usual
    /// gap at the end, and the estimate each tenth of a second from an hour
    /// left to the end of the run, with the time really left.
    fn passes_in_groups(spread: f64) -> (f64, Vec<(f64, f64)>) {
        let mut estimate = TimeLeft::default();
        let mut shown = Vec::new();
        for tenth in 1..=42_000_u32 {
            let t = f64::from(tenth) / 10.0;
            let group = (t / 20.0).ceil() * 20.0;
            for pass in 1..=4_u32 {
                let ended = group - spread * f64::from(4 - pass);
                if (ended - t).abs() < 0.05 {
                    let fraction = (group - 20.0 + f64::from(pass) * 5.0) / 7200.0;
                    estimate.observe(Duration::from_secs_f64(t), fraction);
                }
            }
            if t >= 3600.0 {
                shown.push((secs(estimate.at(Duration::from_secs_f64(t))), 7200.0 - t));
            }
        }
        (estimate.gap().unwrap(), shown)
    }

    /// The estimate never rises, as groups come in or between them, and
    /// stays within 15 % of the time really left. The first report of a
    /// group carries a quarter of the group's progress for the whole gap; the
    /// rise it gives is held back, and the rest of the group brings the
    /// estimate down again within seconds. The later passes of a group read a
    /// little fast (a job cannot tell them from new work that goes quickly,
    /// which must count in full), so the estimate runs a little short and
    /// counts down as fast as it falls from group to group.
    fn counts_down_through_groups(shown: &[(f64, f64)]) {
        for window in shown.windows(2) {
            let ((before, _), (left, truth)) = (window[0], window[1]);
            assert!(left <= before + 1e-6, "rose from {before} to {left}");
            assert!((left / truth - 1.0).abs() <= 0.15, "{left} for {truth}");
        }
    }

    /// Passes that finish together are often read a few polls apart, not
    /// in one: four reports 0.2 s apart every 20 s. The usual gap stays
    /// about 20 s (not a fraction of a second) and the estimate counts down
    /// without rising, groups and all.
    #[test]
    fn req_ui_09_reports_read_a_few_polls_apart_count_as_one_gap() {
        let (gap, shown) = passes_in_groups(0.2);
        assert!((18.0..=20.0).contains(&gap), "usual gap {gap}");
        counts_down_through_groups(&shown);
    }

    /// Passes on four threads that finish over a few seconds, not together:
    /// four reports 1.1 s apart every 20 s. The usual gap stays well above
    /// the 1.1 s between them, and the estimate counts down without rising,
    /// groups and all.
    #[test]
    fn req_ui_09_passes_that_end_seconds_apart_count_as_one_gap() {
        let (gap, shown) = passes_in_groups(1.1);
        assert!(gap > 12.0, "usual gap {gap}");
        counts_down_through_groups(&shown);
    }

    /// One long silence does not make later, ordinary reports count for
    /// less. A steady 1200 s job whose first stage reports only at its end
    /// (120 s, a tenth done) and which then reports every 0.5 s at the same
    /// pace: the estimate is right at 120 s and never rises after it.
    #[test]
    fn req_ui_09_a_long_first_silence_leaves_a_steady_job_exact() {
        let mut estimate = TimeLeft::default();
        estimate.observe(Duration::from_secs(120), 0.1);
        let mut last = secs(estimate.at(Duration::from_secs(120)));
        assert!((last - 1080.0).abs() < 0.01, "{last}");
        let mut t = 120.5;
        while t < 1200.0 {
            estimate.observe(Duration::from_secs_f64(t), t / 1200.0);
            let left = secs(estimate.at(Duration::from_secs_f64(t)));
            assert!(left <= last + 1e-6, "rose to {left} from {last} at {t} s");
            assert!((left - (1200.0 - t)).abs() < 0.01, "{left} at {t} s");
            last = left;
            t += 0.5;
        }
    }

    /// The pause scales with the job's usual gap between reports, but never
    /// so far that the estimate counts down to nothing first. A job whose first report comes
    /// after a minute, at half done, and which then goes silent: with a
    /// pause of two minutes the estimate would count down to nothing first;
    /// instead it stays above nothing and rises.
    #[test]
    fn req_ui_09_a_long_first_gap_does_not_count_down_to_nothing() {
        let mut estimate = TimeLeft::default();
        estimate.observe(Duration::from_secs(60), 0.5);
        let at_report = secs(estimate.at(Duration::from_secs(60)));
        for s in 61..=300_u64 {
            let left = secs(estimate.at(Duration::from_secs(s)));
            assert!(left > 0.0, "counted down to nothing at {s} s");
        }
        let at_end = secs(estimate.at(Duration::from_secs(300)));
        assert!(at_end > at_report, "{at_end} after {at_report}");
    }

    /// A steady job whose steps are long (90 s, 5 min) counts its last step
    /// down without the words going back up: once it says "under a minute
    /// left" it keeps saying so until it ends, and it never reads nothing
    /// before the step is done.
    #[test]
    fn req_ui_09_a_long_last_step_counts_down_without_going_back_up() {
        for step in [90_u32, 300] {
            let total = 10 * step;
            let mut estimate = TimeLeft::default();
            let mut under = false;
            for s in 1..total {
                if s % step == 0 {
                    estimate.observe(
                        Duration::from_secs(s.into()),
                        f64::from(s) / f64::from(total),
                    );
                }
                let Some(left) = estimate.at(Duration::from_secs(s.into())) else {
                    continue;
                };
                let text = time_left_text(left);
                if under {
                    assert_eq!(text, "under a minute left", "{step} s steps, at {s} s");
                }
                under |= text == "under a minute left";
                assert!(
                    left > Duration::ZERO,
                    "{step} s steps: nothing left at {s} s"
                );
            }
            assert!(under, "{step} s steps never said under a minute");
        }
    }

    /// A rise held back near the end of a job whose steps are long does not
    /// let the estimate count down to nothing: steps of 90 s, the eighth
    /// slower than the rest, so its report lifts the estimate while the one
    /// shown is a few seconds from nothing. The estimate stays above nothing
    /// until the job is done.
    #[test]
    fn req_ui_09_a_rise_held_back_near_the_end_does_not_count_down_to_nothing() {
        let mut estimate = TimeLeft::default();
        // Ten steps of 90 s; the eighth (to 720 s) moves the figure only
        // half as far, and the job ends at 990 s.
        let figure = |s: u32| match s / 90 {
            ..=7 => 0.1 * f64::from(s / 90),
            8 => 0.75,
            n => 0.75 + 0.1 * f64::from(n - 8),
        };
        let mut held = false;
        for s in 1..990_u32 {
            if s % 90 == 0 {
                estimate.observe(Duration::from_secs(s.into()), figure(s).min(1.0));
                held |= estimate.rising.is_some();
            }
            if let Some(left) = estimate.at(Duration::from_secs(s.into())) {
                assert!(left > Duration::ZERO, "nothing left at {s} s");
            }
        }
        assert!(held, "no rise was held back");
    }

    /// Once a rise has lasted a pause and is taken, the estimate counts
    /// down through the next step with the clock: it does not stand still
    /// at the risen value until the next report. A job of 5 min steps
    /// whose pace halves.
    #[test]
    fn req_ui_09_after_a_rise_the_time_left_counts_down_through_the_next_step() {
        let mut estimate = TimeLeft::default();
        let figure = |s: u32| {
            let s = f64::from(s);
            if s <= 1800.0 {
                s / 18_000.0
            } else {
                0.1 + (s - 1800.0) / 36_000.0
            }
        };
        let mut taken = None;
        for s in 1..=6000_u32 {
            if s % 300 == 0 {
                let rising = estimate.rising.is_some();
                estimate.observe(Duration::from_secs(s.into()), figure(s));
                if rising && estimate.rising.is_none() && taken.is_none() {
                    taken = Some(s);
                }
            }
        }
        let taken = taken.expect("the rise was never taken");
        let mut estimate = TimeLeft::default();
        for s in (300..=taken).step_by(300) {
            estimate.observe(Duration::from_secs(s.into()), figure(s));
        }
        let start = secs(estimate.at(Duration::from_secs(taken.into())));
        let end = secs(estimate.at(Duration::from_secs((taken + 299).into())));
        assert!(
            (start - end - 299.0).abs() < 1e-6,
            "{start} at {taken} s, {end} a step later"
        );
    }

    /// A stage that reports no count can leave the figure still for minutes
    /// (decision 0218 item 2). The estimate stays shown through it, never
    /// counts down to nothing, and has risen by its end: it does not flicker
    /// off between reports.
    #[test]
    fn req_ui_09_a_long_silent_stage_keeps_the_time_left_and_lets_it_rise() {
        let mut estimate = TimeLeft::default();
        // A steady 1000 s job, 8 min in, then silent for 2 min.
        steady(&mut estimate, 1000.0, 480.0);
        let at_start = secs(estimate.at(Duration::from_secs(480)));
        let mut lowest = at_start;
        for s in (481..=600).step_by(1) {
            let left = secs(estimate.at(Duration::from_secs(s)));
            assert!(left > 0.0, "counted down to nothing at {s} s");
            lowest = lowest.min(left);
        }
        // It dipped by less than the silence lasted, then rose above where
        // it started.
        assert!(lowest > at_start - 120.0, "{lowest} from {at_start}");
        let at_end = secs(estimate.at(Duration::from_secs(600)));
        assert!(at_end > at_start, "{at_end} after {at_start}");
    }

    /// Decision record 0751: the estimate is only as even as the figure.
    /// Where one operation fills half the figure in seconds and the next
    /// takes minutes (measured on the carving project), it starts short and
    /// rises as the slow part goes on, and is worded as an estimate
    /// throughout.
    #[test]
    fn req_ui_09_an_uneven_figure_gives_an_estimate_that_corrects_itself() {
        let mut estimate = TimeLeft::default();
        // Half the figure in 8 s, then 0.05 % a second.
        let mut t = 0.5;
        while t <= 8.0 {
            estimate.observe(Duration::from_secs_f64(t), t / 16.0);
            t += 0.5;
        }
        let mut shown = Vec::new();
        while t <= 120.0 {
            estimate.observe(Duration::from_secs_f64(t), 0.5 + (t - 8.0) / 2000.0);
            if let Some(left) = estimate.at(Duration::from_secs_f64(t)) {
                shown.push(left.as_secs_f64());
            }
            t += 0.5;
        }
        // Shown from the end of the warm-up on, and rising with the slow part.
        assert_eq!(shown.len(), 221, "shown from 10 s to 120 s");
        let first = shown.first().copied().unwrap();
        let last = shown.last().copied().unwrap();
        assert!(last > 5.0 * first, "{first} at 10 s, {last} at 120 s");
    }

    fn progress_of(job: u64, done: u64) -> Event {
        Event::JobProgress {
            job: JobId(job),
            progress: Progress {
                stage: "regenerate".into(),
                done,
                total: Some(RUN_PROGRESS_TOTAL),
            },
        }
    }

    /// The Jobs list gives a running job's time left once warmed up, and
    /// none once it has been cancelled (or has ended any other way).
    #[test]
    fn req_ui_09_no_time_left_after_cancel() {
        let mut log = JobLog::default();
        let t0 = Instant::now();
        log.update_at([started(1, "regenerate"), started(2, "regenerate")], t0);
        for s in 1..=20 {
            let at = t0 + Duration::from_secs(s);
            log.update_at([progress_of(1, s * 10), progress_of(2, s * 10)], at);
        }
        let now = t0 + Duration::from_secs(20);
        // 20 % in 20 s: 80 s left.
        let left = secs(log.time_left_at(JobId(1), now));
        assert!((left - 80.0).abs() < 0.5, "{left}");
        log.update_at([finished(1, Some("cancelled"), true)], now);
        assert_eq!(log.time_left_at(JobId(1), now), None);
        assert_eq!(log.time_left(JobId(1)), None);
        // A failed or finished job has none either; the other still has.
        assert!(log.time_left_at(JobId(2), now).is_some());
        log.update_at([finished(2, None, false)], now);
        assert_eq!(log.time_left_at(JobId(2), now), None);
        assert_eq!(log.time_left_text(JobId(2)), None);
        // A job that reports no total is never estimated.
        log.update_at(
            [
                started(3, "post"),
                Event::JobProgress {
                    job: JobId(3),
                    progress: Progress {
                        stage: "post".into(),
                        done: 4,
                        total: None,
                    },
                },
            ],
            now + Duration::from_secs(30),
        );
        assert_eq!(
            log.time_left_at(JobId(3), now + Duration::from_secs(40)),
            None
        );
    }

    /// A job whose later stage reports no total (checking a mesh) stops
    /// showing the estimate of the stage before; through a silence with the
    /// total still set, the estimate keeps counting down.
    #[test]
    fn req_ui_09_a_stage_with_no_total_shows_no_time_left() {
        let mut log = JobLog::default();
        let t0 = Instant::now();
        log.update_at([started(1, "regenerate")], t0);
        for s in 1..=20 {
            log.update_at([progress_of(1, s * 10)], t0 + Duration::from_secs(s));
        }
        // Silent for 3 s: still shown, counting down.
        let at_report = secs(log.time_left_at(JobId(1), t0 + Duration::from_secs(20)));
        let later = secs(log.time_left_at(JobId(1), t0 + Duration::from_secs(23)));
        assert!(
            (at_report - later - 3.0).abs() < 1e-6,
            "{at_report}, {later}"
        );
        log.update_at(
            [Event::JobProgress {
                job: JobId(1),
                progress: Progress {
                    stage: "check mesh".into(),
                    done: 7,
                    total: None,
                },
            }],
            t0 + Duration::from_secs(24),
        );
        assert_eq!(
            log.time_left_at(JobId(1), t0 + Duration::from_secs(25)),
            None
        );
        assert_eq!(log.time_left_text(JobId(1)), None);
        // A total of nothing gives nothing to estimate from either.
        log.update_at(
            [Event::JobProgress {
                job: JobId(1),
                progress: Progress {
                    stage: "check mesh".into(),
                    done: 0,
                    total: Some(0),
                },
            }],
            t0 + Duration::from_secs(26),
        );
        assert_eq!(
            log.time_left_at(JobId(1), t0 + Duration::from_secs(27)),
            None
        );
        // Back to a stage with a total: shown again.
        log.update_at([progress_of(1, 300)], t0 + Duration::from_secs(30));
        assert!(
            log.time_left_at(JobId(1), t0 + Duration::from_secs(30))
                .is_some()
        );
    }

    /// The estimate is beside the progress figure, never in it: while the
    /// time left rises on a slowdown, the figure still never goes back.
    #[test]
    fn req_ui_09_the_bar_never_goes_back_while_the_time_left_rises() {
        let mut log = JobLog::default();
        let t0 = Instant::now();
        log.update_at([started(1, "simulate")], t0);
        let mut shown = Vec::new();
        let mut done = 0;
        for s in 1..=40 {
            // Fast for 20 s, then a fifth of the rate.
            done += if s <= 20 { 10 } else { 2 };
            let at = t0 + Duration::from_secs(s);
            log.update_at([progress_of(1, done)], at);
            let entry = log.get(JobId(1)).unwrap();
            shown.push((entry.percent().unwrap(), log.time_left_at(JobId(1), at)));
        }
        assert!(shown.windows(2).all(|w| w[0].0 <= w[1].0), "{shown:?}");
        let at_20 = secs(shown[19].1);
        let at_40 = secs(shown[39].1);
        assert!(at_40 > at_20, "{at_40} after {at_20}");
    }

    /// Always "about", and coarser the longer it is: it reads as an
    /// estimate, never a promise.
    #[test]
    fn req_ui_09_the_time_left_is_worded_as_an_estimate() {
        let text = |s| time_left_text(Duration::from_secs(s));
        assert_eq!(text(0), "under a minute left");
        assert_eq!(text(59), "under a minute left");
        assert_eq!(text(60), "about 1 min left");
        // Rounded up in every band, never down.
        assert_eq!(text(89), "about 2 min left");
        assert_eq!(text(170), "about 3 min left");
        assert_eq!(text(9 * 60), "about 9 min left");
        assert_eq!(text(9 * 60 + 20), "about 10 min left");
        assert_eq!(text(11 * 60), "about 15 min left");
        assert_eq!(text(25 * 60), "about 25 min left");
        assert_eq!(text(59 * 60), "about 1 h left");
        assert_eq!(text(60 * 60 + 1), "about 1 h 10 min left");
        assert_eq!(text(80 * 60), "about 1 h 20 min left");
        assert_eq!(text(81 * 60), "about 1 h 30 min left");
        for s in [61, 600, 4000, 100_000] {
            assert!(text(s).starts_with("about "), "{}", text(s));
        }
        assert!(TIME_LEFT_NOTE.contains("estimate"));
    }
}
