//! The battle's standing weather (Brilliant Diamond's looping effect of rain, sun, hail or sandstorm on the field's middle).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle_director::{self, Beat, Player};
    use firered_native_prototype::show::ShowEvent;

    /// The rules' weather reaches the stage through the real path (their event, the beats, the player stepping them): rain set
    /// asks for the rain's effect until the rules end it, ahead of the line that says so.
    #[test]
    fn a_weather_the_rules_set_is_asked_for_until_they_end_it() {
        let mut p = Player::default();
        p.begin(vec![Beat::Choose]);
        p.step(0.01, false, false);
        let turn = |p: &mut Player, kind: u8, line: &str| {
            let beats = battle_director::turn_beats(&[ShowEvent::WeatherChanged { kind }, ShowEvent::Line { text: line.into(), id: None }], false, "", true);
            let weather = beats.iter().position(|b| matches!(b, Beat::Weather(k) if *k == kind)).expect("a weather beat");
            assert!(weather < beats.iter().position(|b| matches!(b, Beat::Line(_) | Beat::Message(..))).expect("its line"));
            p.chosen(beats);
            for _ in 0..4000 {
                p.step(1. / 60., true, false);
                if p.choosing() {
                    break;
                }
            }
        };
        assert_eq!(asked(p.weather, true), None);
        turn(&mut p, 2, "It started to rain!");
        assert_eq!(asked(p.weather, true), Some("rain"));
        assert_eq!(asked(p.weather, false), None, "nothing while no battle is shown");
        turn(&mut p, 0, "The rain stopped.");
        assert_eq!(asked(p.weather, true), None);
        assert_eq!([1, 3, 4].map(|k| asked(k, true)), [Some("sun"), Some("hail"), Some("sand")]);
    }
}
