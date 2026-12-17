//! The oscillator, its EFC and its ovens' monitors on the board's nets.

use mc683xx_board::Board;
use mc683xx_board::peripheral::Drive;
use mc683xx_board::peripheral::Peripheral;
use mc683xx_board::registry::Context;
use mc683xx_board::registry::ParameterError;
use mc683xx_board::registry::PortSpec;
use mc683xx_board::signal::Kind;
use mc683xx_board::signal::Signal;
use mc683xx_board::time::Clock as NetClock;
use mc683xx_board::time::Moment;
use mc683xx_board::time::Span as BoardSpan;
use mc683xx_board::time::Time;
use mc683xx_cpu32::Frequency;
use mc683xx_cpu32::NANOHERTZ_PER_HERTZ;
use mc683xx_cpu32::state::StateError;
use mc683xx_mc68331::Mc68331;

use super::EFC_CODES;
use super::EFC_VREF_NEGATIVE;
use super::EFC_VREF_POSITIVE;
use super::Span;
use super::adc_span;
use super::adc_volts;
use super::crystal;
use super::invalid;
use super::span;
use super::warmth;
use crate::board::analog::Oven;
use crate::board::analog::OvenOutput;
use crate::board::analog::Warmth;
use crate::board::clock::IDEAL_HZ;
use crate::board::ocxo::Config as OcxoConfig;
use crate::board::ocxo::Crystal;
use crate::board::ocxo::FASTEST;
use crate::board::ocxo::Ocxo;
use crate::board::ocxo::State as OcxoState;
use crate::board::ocxo::Terms as OcxoTerms;
use crate::board::ocxo::Truth;
use crate::board::parameters::ocxo as keys;
use crate::board::snapshot;
use crate::board::system_clock::board_cycles;
use crate::board::system_clock::board_time;
use crate::board::time::Cycles;

/// The EFC DAC's word whose output is `volts` on `efc`, the nearest,
/// within its 16 bits: the AD569's VOUT taken back to its code, so that
/// the oscillator sees the word the firmware wrote, as on the Unicorn
/// board (ocxo.rs).
pub(super) fn efc_word(efc: Span, volts: f64) -> u16 {
    let code = efc.code(volts, EFC_CODES);
    // a whole number within the DAC's 16 bits
    code.round().clamp(0.0, f64::from(u16::MAX)) as u16
}

/// `ocxo`: the oscillator, its EFC, `efc`, an analog input in volts,
/// the AD569's output, which it takes back to the DAC's word
/// (`efc_word`); its 10 MHz, `out`, a clock output; the outer oven's
/// control, `outer_oven`, a logic input the model does not act on; and
/// its ovens' monitors, analog outputs in volts, sampled as they warm:
/// `oven_current`, `oven_monitor` and `outer_oven_monitor` (ovens.md).  Its parameters are `Config`'s, fractional frequencies:
/// `offset`, `aging` (a day), `warm_up`, `efc_gain` (the firmware's G),
/// `white_fm`, `random_walk_fm`, each 0 unless given but the gain;
/// `warm_up_seconds` and `warm_up_settled`, its warm-up's place at
/// power-up (`warmth`); `aging_seconds`, `noise_draws`, `random_walk`
/// and `frequency_steps`, its crystal's (`crystal`); `hz`,
/// which must be the model's 10 MHz; `efc_vref_negative` and
/// `efc_vref_positive`, the EFC DAC's span, and `adc_vref_volts`, the
/// ADC's, volts; and `part`.  Its noise is from the
/// part's own seed.
///
/// `out` is mc683xx-board's clock net: the frequency in nanohertz from
/// a time on, its phase carried across each change.  The model's
/// frequency is constant between its changes (ocxo.rs), and the part
/// drives each: the EFC's strobe, a draw of the noise, a fault's
/// frequency step at once, and, while aging or warm-up move it, a
/// retune every `RETUNE` of board time, the event-level approximation
/// of a frequency that drifts between.
#[derive(Debug)]
pub(super) struct OcxoPart {
    /// The model.
    pub(super) ocxo: Ocxo,
    /// The ovens' monitors.
    oven: Oven,
    /// The clock last driven on `out`, none before power-on.
    driven: Option<NetClock>,
    /// When it next retunes for its drift, while it drifts: on the
    /// whole second of board time, whatever else drives `out`.
    retune: Option<Time>,
    /// When a fault's frequency step was given, until it is driven onto
    /// `out`, at once.
    stepped: Option<Time>,
    /// The EFC DAC's span, which its input is taken back over.
    efc: Span,
    /// The ADC's span, which its monitors are given over.
    adc: Span,
}

/// The part's snapshot: the model's, and the part's own pending state.
/// Its spans are its configuration, which a restore checks against the
/// part's own rather than takes.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PartState {
    /// The model's.
    ocxo: OcxoState,
    /// The ovens' monitors' warm-up.
    oven: Warmth,
    /// `OcxoPart`'s fields of the same names.
    driven: Option<NetClock>,
    retune: Option<Time>,
    stepped: Option<Time>,
    /// The EFC DAC's span and the ADC's, each its ends (`ends`).
    efc: (f64, f64),
    adc: (f64, f64),
}

/// `span`'s ends, low then high, as a snapshot holds it.
fn ends(span: Span) -> (f64, f64) {
    (span.low, span.high)
}

/// A drifting oscillator's retune interval: a second of board time, the
/// noise's interval too (ocxo.rs).
const RETUNE: BoardSpan = BoardSpan::from_secs(1);

/// Its frequency's parameter, which must be the model's.
const HZ: &str = "hz";

impl OcxoPart {
    /// Its EFC input.
    const EFC: usize = 0;
    /// Its clock output.
    const OUT: usize = 1;
    /// Its first monitor; the rest follow in `MONITORS`' order.
    const FIRST_MONITOR: usize = 3;
    /// Its ovens' monitors, in port order.
    const MONITORS: [(&str, OvenOutput); 3] = [
        ("oven_current", OvenOutput::Current),
        ("oven_monitor", OvenOutput::Oven),
        ("outer_oven_monitor", OvenOutput::DoubleOven),
    ];

    /// Its ports.
    pub(super) fn ports() -> Vec<PortSpec> {
        let monitors = Self::MONITORS
            .iter()
            .map(|(name, _)| PortSpec::output(*name, Kind::Analog));
        [
            PortSpec::input("efc", Kind::Analog),
            PortSpec::output("out", Kind::Clock),
            PortSpec::input("outer_oven", Kind::Logic),
        ]
        .into_iter()
        .chain(monitors)
        .collect()
    }

    /// From its parameters (`OcxoPart`).
    pub(super) fn from_parameters(context: &Context<'_>) -> Result<Self, ParameterError> {
        if let Some(hz) = context.parameters.integer::<u64>(HZ)?
            && hz != IDEAL_HZ
        {
            return Err(invalid(
                HZ,
                format!("the model's oscillator is {IDEAL_HZ} Hz"),
            ));
        }
        let term = |key| context.parameters.float(key);
        let config = OcxoTerms {
            offset: term(keys::OFFSET)?,
            aging: term(keys::AGING)?,
            warm_up: term(keys::WARM_UP)?,
            efc_gain: term(keys::EFC_GAIN)?,
            white_fm: term(keys::WHITE_FM)?,
            random_walk_fm: term(keys::RANDOM_WALK_FM)?,
        }
        .over(OcxoConfig::default());
        let warmth = warmth(context)?;
        let mut ocxo = Ocxo::resumed(
            config,
            context.environment.seed_for(context.name),
            crystal(context)?,
        )
        .map_err(|error| invalid(error.term(), error.to_string()))?;
        ocxo.set_warmth(warmth, Cycles(0));
        let retune = ocxo.drifts().then_some(Time::ZERO + RETUNE);
        Ok(Self {
            ocxo,
            oven: Oven { warmth },
            driven: None,
            retune,
            stepped: None,
            efc: span(context, EFC_VREF_NEGATIVE, EFC_VREF_POSITIVE)?,
            adc: adc_span(context)?,
        })
    }

    /// Its frequency stepped by `step` at `now`, its clock output driven
    /// at once.
    fn step(&mut self, step: f64, now: Time) {
        self.ocxo.step(step, board_cycles(now));
        self.stepped = Some(now);
    }

    /// Its frequency at `now` onto `out`, if it changed.
    fn drive_clock(&mut self, now: Time, drive: &mut Drive<'_>) {
        let offset = self.ocxo.frequency(board_cycles(now));
        // nanohertz of 10 MHz, within u64 for any offset an oven holds
        let nanohertz = (IDEAL_HZ as f64 * NANOHERTZ_PER_HERTZ as f64 * (1.0 + offset)).round();
        let frequency = Frequency::from_nanohertz(nanohertz.max(0.0) as u64);
        let clock = match self.driven {
            Some(driven) if driven.frequency == frequency => return,
            Some(driven) => driven.retuned(frequency, now),
            None => NetClock::new(frequency, now),
        };
        self.driven = Some(clock);
        drive.drive(Self::OUT, Signal::Clock(clock));
    }
}

impl Peripheral for OcxoPart {
    fn save(&self) -> Result<Vec<u8>, StateError> {
        Ok(snapshot::save(&PartState {
            ocxo: self
                .ocxo
                .state()
                .map_err(|error| StateError::unsupported(error.to_string()))?,
            oven: self.oven.warmth,
            driven: self.driven,
            retune: self.retune,
            stepped: self.stepped,
            efc: ends(self.efc),
            adc: ends(self.adc),
        }))
    }

    fn restore(&mut self, snapshot: &[u8]) -> Result<(), StateError> {
        let state: PartState = snapshot::load(snapshot)?;
        for (name, saved, built) in [
            ("EFC DAC's span", state.efc, ends(self.efc)),
            ("ADC's span", state.adc, ends(self.adc)),
        ] {
            if saved != built {
                return Err(StateError::mismatch(format!(
                    "the oscillator's {name} is {built:?}, the snapshot's {saved:?}"
                )));
            }
        }
        // the fastest an oscillator a snapshot holds drives, and the
        // phase it comes to by the board's last time
        let fastest = IDEAL_HZ * NANOHERTZ_PER_HERTZ * FASTEST;
        let furthest = u128::from(fastest) * u128::from(Time::MAX.picos());
        if state.driven.is_some_and(|clock| {
            clock.frequency.nanohertz() > fastest || clock.phase.units() > furthest
        }) {
            return Err(StateError::invalid(
                "the oscillator's clock, past any it drives",
            ));
        }
        if !state.oven.possible() {
            return Err(StateError::invalid(format!(
                "the oscillator's oven warm-up {:?}",
                state.oven
            )));
        }
        // the model last: it checks before it changes
        self.ocxo.restore(state.ocxo)?;
        self.oven.warmth = state.oven;
        self.driven = state.driven;
        self.retune = state.retune;
        self.stepped = state.stepped;
        Ok(())
    }

    fn power_on(&mut self, drive: &mut Drive<'_>) {
        self.drive_clock(drive.now(), drive);
    }

    fn input(&mut self, port: usize, signal: Signal, drive: &mut Drive<'_>) {
        let now = drive.now();
        if let (Self::EFC, Signal::Analog(volts)) = (port, signal) {
            self.ocxo
                .set_efc(efc_word(self.efc, volts), board_cycles(now));
            self.drive_clock(now, drive);
        }
    }

    fn analog_output(&mut self, port: usize, moment: Moment) -> Option<f64> {
        let (_, output) = Self::MONITORS.get(port.checked_sub(Self::FIRST_MONITOR)?)?;
        Some(adc_volts(
            self.adc,
            self.oven.level(*output, board_cycles(moment.now())),
        ))
    }

    fn next_event(&self, _: Moment) -> Option<Time> {
        let noise = self.ocxo.next_event().map(board_time);
        noise
            .into_iter()
            .chain(self.retune)
            .chain(self.stepped)
            .min()
    }

    fn advance(&mut self, drive: &mut Drive<'_>) {
        let now = drive.now();
        self.ocxo.advance(board_cycles(now));
        if self.retune.is_some_and(|retune| retune <= now) {
            self.retune = self.ocxo.drifts().then_some(now + RETUNE);
        }
        self.stepped = None;
        self.drive_clock(now, drive);
    }
}

/// `board`'s oscillator, the part `name`, and its oven settled at the
/// end of their warm-up now: whether the board has the part.
pub(crate) fn settle(board: &mut Board<Mc68331>, name: &str) -> bool {
    let now = board_cycles(board.now());
    board
        .peripheral_mut::<OcxoPart>(name)
        .ok()
        .map(|mut part| {
            part.oven.warmth = Warmth::Settled;
            part.ocxo.set_warmth(Warmth::Settled, now);
        })
        .is_some()
}

/// `board`'s oscillator, the part `name`, its frequency stepped by
/// `step` now, its clock output driven at once: whether the board has
/// the part.
pub(crate) fn step(board: &mut Board<Mc68331>, name: &str, step: f64) -> bool {
    let now = board.now();
    board
        .peripheral_mut::<OcxoPart>(name)
        .ok()
        .map(|mut part| part.step(step, now))
        .is_some()
}

/// `board`'s oscillator's crystal, the part `name`, as it stands now,
/// if the board has the part.
pub(crate) fn crystal_now(board: &Board<Mc68331>, name: &str) -> Option<Crystal> {
    let now = board_cycles(board.now());
    board
        .peripheral::<OcxoPart>(name)
        .ok()
        .map(|part| part.ocxo.crystal(now))
}

/// `board`'s oscillator, the part `name`, where it stood at `at`, which
/// the board has come to, if the board has the part (`Ocxo::truth`).
pub(crate) fn truth_at(board: &Board<Mc68331>, name: &str, at: Time) -> Option<Truth> {
    board
        .peripheral::<OcxoPart>(name)
        .ok()
        .map(|part| part.ocxo.truth(board_cycles(at)))
}

/// `board`'s oscillator's fractional frequency offset now, the part
/// `name`, if the board has the part.
#[cfg(test)]
pub(crate) fn frequency_now(board: &Board<Mc68331>, name: &str) -> Option<f64> {
    let now = board_cycles(board.now());
    board
        .peripheral::<OcxoPart>(name)
        .ok()
        .map(|part| part.ocxo.frequency(now))
}

/// `board`'s oscillator's oven's `output` level now, ADC counts, the
/// part `name`, if the board has the part.
#[cfg(test)]
pub(crate) fn oven_level_now(
    board: &Board<Mc68331>,
    name: &str,
    output: OvenOutput,
) -> Option<f64> {
    let now = board_cycles(board.now());
    board
        .peripheral::<OcxoPart>(name)
        .ok()
        .map(|part| part.oven.level(output, now))
}

#[cfg(test)]
mod tests {
    use std::any::Any;

    use mc683xx_board::Environment;
    use mc683xx_board::peripheral::Driven;
    use mc683xx_board::peripheral::Peripheral;
    use mc683xx_board::registry::Context;
    use mc683xx_board::registry::Parameters;
    use mc683xx_board::signal::Signal;
    use mc683xx_board::time::Clock as NetClock;
    use mc683xx_board::time::Span as BoardSpan;
    use mc683xx_board::time::Time;
    use mc683xx_cpu32::state::StateError;
    use proptest::prelude::ProptestConfig;
    use proptest::prelude::any;
    use proptest::prop_assert;
    use proptest::prop_assert_eq;
    use proptest::proptest;

    use super::super::EFC_CODES;
    use super::super::OCXO;
    use super::OcxoPart;
    use super::PartState;
    use super::ends;
    use crate::board::analog::Warmth;
    use crate::board::clock::Clock;
    use crate::board::ocxo::Ocxo;
    use crate::board::snapshot;
    use crate::board::system_clock::board_cycles;
    use crate::board::system_clock::test_drive;
    use crate::board::system_clock::test_moment;

    /// The part's name and its run's seed.
    const NAME: &str = "ocxo";
    const SEED: u64 = 7;
    /// An oscillator whose every term moves it: warming, aging, noisy.
    const DRIFTING: &str = "offset = 1e-8\naging = 1e-9\nwarm_up = 5e-8\n\
                            white_fm = 1e-11\nrandom_walk_fm = 1e-12";
    /// Where every run ends, well inside the warm-up.
    const END: Time = Time::from_secs(20);

    /// What a run gives the part at a time.
    #[derive(Debug, Clone, Copy)]
    enum Input {
        /// A word the EFC's DAC is strobed with.
        Word(u16),
        /// An `ocxo-step` fault's frequency step.
        Step(f64),
    }

    /// The part from the parameters `table`, not yet powered.
    fn built(table: &str) -> OcxoPart {
        let parameters = Parameters::parse(table).expect("a table");
        let mut environment = Environment::default();
        environment.seed = SEED;
        OcxoPart::from_parameters(&Context::new(NAME, &parameters, &environment)).expect("built")
    }

    /// The part from `table`, powered on.
    fn powered(table: &str) -> OcxoPart {
        let mut part = built(table);
        part.power_on(&mut test_drive(Time::ZERO));
        part
    }

    /// `milliseconds` of board time.
    fn at(milliseconds: u64) -> Time {
        Time::ZERO + BoardSpan::from_millis(milliseconds)
    }

    /// Every run's inputs: a word each second at .3 s, and two steps.
    fn inputs() -> Vec<(Time, Input)> {
        let words = (1..20).map(|second| {
            let word = 0x8000 + (second * 37 % 200) - 100;
            (at(second * 1000 + 300), Input::Word(word as u16))
        });
        words
            .chain([
                (at(7250), Input::Step(1e-9)),
                (at(15_500), Input::Step(-2e-9)),
            ])
            .collect()
    }

    /// The clocks the part drives after `from` to `to`, its inputs given
    /// before its own events at one time, and its events at `to` taken
    /// if `through`.
    fn run(part: &mut OcxoPart, from: Time, to: Time, through: bool) -> Vec<NetClock> {
        let mut pending: Vec<_> = inputs()
            .into_iter()
            .filter(|(at, _)| *at > from && *at <= to)
            .collect();
        pending.sort_by_key(|(at, _)| *at);
        let mut pending = pending.into_iter().peekable();
        let mut clocks = Vec::new();
        let mut keep = |driven: Vec<Driven>| {
            clocks.extend(driven.into_iter().filter_map(|driven| match driven.signal {
                Signal::Clock(clock) => Some(clock),
                _ => None,
            }));
        };
        loop {
            let event = part
                .next_event(test_moment(from))
                .filter(|event| *event < to || through && *event == to);
            let input = pending.peek().copied();
            match (event, input) {
                (_, Some((now, input))) if event.is_none_or(|event| now <= event) => {
                    pending.next();
                    let mut drive = test_drive(now);
                    match input {
                        Input::Word(word) => {
                            let volts = part.efc.volts(f64::from(word), EFC_CODES);
                            part.input(OcxoPart::EFC, Signal::Analog(volts), &mut drive);
                        }
                        Input::Step(step) => part.step(step, now),
                    }
                    keep(drive.finish().driven);
                }
                (Some(now), _) => {
                    let mut drive = test_drive(now);
                    part.advance(&mut drive);
                    keep(drive.finish().driven);
                }
                (None, _) => return clocks,
            }
        }
    }

    /// Where `part` stands at `now`, and what it says of the 64 s
    /// before: its phase, frequency and truth at each tenth of a second.
    fn standing(part: &OcxoPart, now: Time) -> Vec<String> {
        (0..=200)
            .map(|tenth| {
                let back = BoardSpan::from_millis(tenth * 100).picos();
                let at = board_cycles(Time::from_picos(now.picos().saturating_sub(back)));
                let ocxo = &part.ocxo;
                format!(
                    "{:?} {} {:?}",
                    ocxo.phase(at),
                    ocxo.frequency(at).to_bits(),
                    ocxo.truth(at)
                )
            })
            .collect()
    }

    fn saved(part: &OcxoPart) -> Vec<u8> {
        part.save().expect("saved")
    }

    /// Saved at an awkward instant, restored into a part just built, and
    /// both driven on to `END` with the same inputs: the same clocks
    /// driven, the same phase, frequency and truth, the same snapshot.
    #[test]
    fn a_restored_oscillator_runs_on_as_the_saved_one() {
        let instants = [
            (Time::ZERO, true, "at power-on, before the first write"),
            (at(100), true, "before the first write"),
            (at(5000), false, "a noise draw due, not taken"),
            (at(5000), true, "right after a noise draw"),
            (at(5500), true, "mid-second"),
            (at(6300), true, "right after a DAC write"),
            (at(7250), false, "after an ocxo-step, before it is driven"),
            (at(7250), true, "after an ocxo-step"),
            (at(12_000), true, "mid-warm-up"),
        ];
        let mut straight = powered(DRIFTING);
        let all = run(&mut straight, Time::ZERO, END, true);
        for (cut, through, instant) in instants {
            let mut first = powered(DRIFTING);
            run(&mut first, Time::ZERO, cut, through);
            let snapshot = saved(&first);
            let mut restored = built(DRIFTING);
            restored.restore(&snapshot).expect(instant);
            assert_eq!(saved(&restored), snapshot, "round trip, {instant}");
            assert_eq!(standing(&restored, cut), standing(&first, cut), "{instant}");
            run(&mut first, cut, END, true);
            let on = run(&mut restored, cut, END, true);
            let mut straight_part = powered(DRIFTING);
            let before = run(&mut straight_part, Time::ZERO, cut, through).len();
            assert_eq!(on, all[before..], "clocks driven, {instant}");
            assert_eq!(
                standing(&restored, END),
                standing(&straight, END),
                "{instant}"
            );
            assert_eq!(saved(&restored), saved(&straight), "{instant}");
            assert_eq!(saved(&first), saved(&straight), "{instant}");
        }
    }

    /// A part built with another configuration refuses the snapshot,
    /// naming the difference, and is left as it was.
    #[test]
    fn another_configuration_is_refused_by_name() {
        let mut part = powered(DRIFTING);
        run(&mut part, Time::ZERO, at(6300), true);
        let snapshot = saved(&part);
        for (table, named) in [
            ("offset = 2e-8", "offset"),
            ("random_walk_fm = 0.0", "random_walk_fm"),
            ("efc_vref_positive = 4.0", "EFC DAC's span"),
            ("adc_vref_volts = 4.5", "ADC's span"),
        ] {
            let other = DRIFTING
                .lines()
                .filter(|line| !line.starts_with(table.split(' ').next().expect("a key")))
                .chain([table])
                .collect::<Vec<_>>()
                .join("\n");
            let mut target = powered(&other);
            let before = saved(&target);
            let refused = target.restore(&snapshot);
            assert!(
                matches!(&refused, Err(StateError::Mismatch(what)) if what.contains(named)),
                "{table}: {refused:?}"
            );
            assert_eq!(saved(&target), before, "{table}: unchanged");
        }
    }

    /// Every truncation is refused and every altered byte taken without
    /// a panic, a refusal leaving the part as it was and one taken
    /// running on to `END` (`snapshot::check_refusals`).
    #[test]
    fn a_damaged_snapshot_is_refused_or_taken_whole() {
        let mut part = powered(DRIFTING);
        run(&mut part, Time::ZERO, at(6300), true);
        let mut fresh = powered(DRIFTING);
        snapshot::check_refusals(&mut fresh, &saved(&part), &|taken| {
            let taken = (taken as &mut dyn Any)
                .downcast_mut::<OcxoPart>()
                .expect("the oscillator");
            run(taken, at(6300), END, true);
        });
    }

    /// A snapshot no run could have saved is refused, the part unchanged.
    #[test]
    fn an_impossible_oven_is_refused() {
        let mut part = powered(DRIFTING);
        let mut state: PartState = snapshot::load(&saved(&part)).expect("its own");
        state.oven = Warmth::Warming { head_start: -1.0 };
        let before = saved(&part);
        assert!(matches!(
            part.restore(&snapshot::save(&state)),
            Err(StateError::Invalid(_))
        ));
        assert_eq!(saved(&part), before);
    }

    /// The part's snapshot keeps its shape (`snapshot::check_shape`).
    #[test]
    fn the_snapshot_keeps_its_shape() {
        let state = PartState {
            ocxo: Ocxo::default().state().expect("saved"),
            oven: Warmth::Settled,
            driven: Some(NetClock::new(
                mc683xx_cpu32::Frequency::from_hz(10_000_000),
                Time::from_secs(1),
            )),
            retune: Some(Time::from_secs(2)),
            stepped: Some(Time::from_secs(3)),
            efc: ends(built("").efc),
            adc: ends(built("").adc),
        };
        snapshot::check_shape(OCXO, &snapshot::save(&state));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        /// Bytes cut short, changed or spliced never panic a restore,
        /// nor the run on from one taken; one refused leaves the part
        /// as it was, and one cut short is always refused.
        #[test]
        fn a_corrupted_snapshot_never_panics(
            cut in any::<proptest::sample::Index>(),
            flip in any::<proptest::sample::Index>(),
            mask in 1u8..,
            splice in proptest::collection::vec(any::<u8>(), 0..24),
        ) {
            let mut source = powered(DRIFTING);
            run(&mut source, Time::ZERO, at(6300), true);
            let snapshot = saved(&source);
            let mut target = powered(DRIFTING);
            run(&mut target, Time::ZERO, at(2000), true);
            let before = saved(&target);

            let short = &snapshot[..cut.index(snapshot.len())];
            prop_assert!(target.restore(short).is_err());
            prop_assert_eq!(saved(&target), before.clone());

            let mut flipped = snapshot.clone();
            flipped[flip.index(snapshot.len())] ^= mask;
            let mut spliced = snapshot[..cut.index(snapshot.len())].to_vec();
            spliced.extend(&splice);
            spliced.extend(&snapshot[flip.index(snapshot.len())..]);
            for corrupted in [flipped, spliced] {
                let mut target = powered(DRIFTING);
                run(&mut target, Time::ZERO, at(2000), true);
                if target.restore(&corrupted).is_err() {
                    prop_assert_eq!(saved(&target), before.clone());
                } else {
                    run(&mut target, at(6300), END, true);
                    standing(&target, END);
                }
            }
        }
    }
}
