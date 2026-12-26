//! Guard nodes of the garrison: their states, transitions and sensor readings.

use std::ops::RangeInclusive;

/// Alert level an inactive node gets when it wakes up.
const WAKE_ALERT: u8 = 10;
const ALERT_STEP: u8 = 20;
const MAX_ALERT: u8 = 100;

/// Readings outside this range are physically impossible, so the sensor is broken.
const SENSOR_RANGE: RangeInclusive<f64> = 0.0..=100.0;
const CRITICAL_VALUE: f64 = 90.0;

/// A node is in exactly one state, and each state carries only the data it really has.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeState {
    Inactive,
    /// Alert level, from 0 to `MAX_ALERT`.
    Alert(u8),
    /// Code of the incident that locked the node.
    Locked(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    pub offset: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SensorReading {
    pub value: f64,
    pub ts: u64,
    /// A reading can exist even when the sensor was never calibrated.
    pub calibration: Option<Calibration>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardNode {
    pub id: String,
    pub state: NodeState,
    /// Not every node has a sensor.
    pub sensor: Option<SensorReading>,
}

impl GuardNode {
    /// Raises the alert. A locked node stays locked: only `unlock` may open it.
    pub fn escalate(&mut self) {
        match &mut self.state {
            NodeState::Inactive => self.state = NodeState::Alert(WAKE_ALERT),
            // `saturating_add` keeps levels near 255 from overflowing `u8`.
            NodeState::Alert(level) => *level = level.saturating_add(ALERT_STEP).min(MAX_ALERT),
            NodeState::Locked(_) => {}
        }
    }

    /// Lowers the alert; a node that has calmed down completely becomes inactive.
    pub fn calm_down(&mut self) {
        match &mut self.state {
            NodeState::Alert(level) if *level > ALERT_STEP => *level -= ALERT_STEP,
            NodeState::Alert(_) => self.state = NodeState::Inactive,
            NodeState::Inactive | NodeState::Locked(_) => {}
        }
    }

    /// Locks the node after an incident. A second lock keeps the first incident code,
    /// so the record of what locked the node is never lost.
    pub fn lock(&mut self, code: String) {
        match &self.state {
            NodeState::Inactive | NodeState::Alert(_) => self.state = NodeState::Locked(code),
            NodeState::Locked(_) => {}
        }
    }

    /// Closes the incident: unlocks the node if the code matches and tells whether it did.
    pub fn unlock(&mut self, code: &str) -> bool {
        match &self.state {
            NodeState::Locked(expected) if expected == code => {
                self.state = NodeState::Inactive;
                true
            }
            NodeState::Locked(_) | NodeState::Inactive | NodeState::Alert(_) => false,
        }
    }
}

pub fn describe(node: &GuardNode) -> String {
    match &node.state {
        NodeState::Inactive => format!("Вузол {} неактивний.", node.id),
        NodeState::Alert(level) => format!("Вузол {} у тривозі, рівень {level}.", node.id),
        NodeState::Locked(code) => format!("Вузол {} заблокований, код {code}.", node.id),
    }
}

/// Describes the sensor, handling both levels of missing data explicitly.
pub fn sensor_summary(node: &GuardNode) -> String {
    // First level: the node may have no sensor at all.
    let reading = match &node.sensor {
        Some(reading) => reading,
        None => return "Сенсор не підключений".to_string(),
    };
    // Second level: the reading may have no calibration data.
    let calibration = match &reading.calibration {
        Some(calibration) => format!(", калібр {:+.1}", calibration.offset),
        None => ", без калібрування".to_string(),
    };

    let SensorReading { value, ts, .. } = reading;
    // NaN is not contained in any range, so it is reported here as well.
    if !SENSOR_RANGE.contains(value) {
        format!("Сенсор несправний: {value:.1} о {ts}{calibration}")
    } else if *value > CRITICAL_VALUE {
        format!("КРИТИЧНО: {value:.1} о {ts}{calibration}")
    } else {
        format!("Показник {value:.1} о {ts}{calibration}")
    }
}

/// Returns the corrected value, or `None` if the sensor or its calibration is missing.
pub fn calibrated_value(node: &GuardNode) -> Option<f64> {
    let reading = node.sensor.as_ref()?;
    let calibration = reading.calibration.as_ref()?;
    Some(reading.value + calibration.offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(state: NodeState) -> GuardNode {
        GuardNode {
            id: "PX-01".into(),
            state,
            sensor: None,
        }
    }

    fn node_with_sensor(value: f64, offset: Option<f64>) -> GuardNode {
        GuardNode {
            sensor: Some(SensorReading {
                value,
                ts: 1700,
                calibration: offset.map(|offset| Calibration { offset }),
            }),
            ..node(NodeState::Inactive)
        }
    }

    fn locked(code: &str) -> NodeState {
        NodeState::Locked(code.into())
    }

    #[test]
    fn describe_reports_state() {
        assert_eq!(
            describe(&node(NodeState::Inactive)),
            "Вузол PX-01 неактивний."
        );
        assert_eq!(
            describe(&node(NodeState::Alert(42))),
            "Вузол PX-01 у тривозі, рівень 42."
        );
        assert_eq!(
            describe(&node(locked("INC-9"))),
            "Вузол PX-01 заблокований, код INC-9."
        );
    }

    #[test]
    fn escalate_handles_every_state() {
        let cases = [
            (NodeState::Inactive, NodeState::Alert(10)),
            (NodeState::Alert(10), NodeState::Alert(30)),
            (NodeState::Alert(90), NodeState::Alert(100)),
            (NodeState::Alert(u8::MAX), NodeState::Alert(100)),
            (locked("INC-9"), locked("INC-9")),
        ];
        for (before, after) in cases {
            let mut node = node(before);
            node.escalate();
            assert_eq!(node.state, after);
        }
    }

    #[test]
    fn calm_down_handles_every_state() {
        let cases = [
            (NodeState::Inactive, NodeState::Inactive),
            (NodeState::Alert(50), NodeState::Alert(30)),
            (NodeState::Alert(20), NodeState::Inactive),
            (locked("INC-9"), locked("INC-9")),
        ];
        for (before, after) in cases {
            let mut node = node(before);
            node.calm_down();
            assert_eq!(node.state, after);
        }
    }

    #[test]
    fn lock_handles_every_state_and_keeps_the_first_code() {
        for before in [NodeState::Inactive, NodeState::Alert(42)] {
            let mut node = node(before);
            node.lock("INC-9".into());
            assert_eq!(node.state, locked("INC-9"));
        }

        let mut node = node(locked("INC-9"));
        node.lock("INC-10".into());
        assert_eq!(node.state, locked("INC-9"));
    }

    #[test]
    fn unlock_needs_a_locked_node_and_the_right_code() {
        for state in [NodeState::Inactive, NodeState::Alert(42), locked("INC-9")] {
            let mut node = node(state.clone());
            assert!(!node.unlock("wrong"));
            assert_eq!(node.state, state);
        }

        let mut node = node(locked("INC-9"));
        assert!(node.unlock("INC-9"));
        assert_eq!(node.state, NodeState::Inactive);
    }

    #[test]
    fn transitions_work_in_sequence() {
        let mut node = node(NodeState::Alert(10));
        node.escalate();
        assert_eq!(node.state, NodeState::Alert(30));
        node.lock("INC-9".into());
        node.escalate();
        node.calm_down();
        assert_eq!(node.state, locked("INC-9"));
        assert!(node.unlock("INC-9"));
        node.escalate();
        assert_eq!(node.state, NodeState::Alert(10));
    }

    #[test]
    fn sensor_summary_handles_missing_data_on_both_levels() {
        assert_eq!(
            sensor_summary(&node(NodeState::Inactive)),
            "Сенсор не підключений"
        );
        assert_eq!(
            sensor_summary(&node_with_sensor(42.0, None)),
            "Показник 42.0 о 1700, без калібрування"
        );
        assert_eq!(
            sensor_summary(&node_with_sensor(42.0, Some(-1.5))),
            "Показник 42.0 о 1700, калібр -1.5"
        );
    }

    #[test]
    fn sensor_summary_flags_critical_and_impossible_values() {
        let summary = |value| sensor_summary(&node_with_sensor(value, None));
        assert!(summary(90.0).starts_with("Показник"));
        assert!(summary(90.1).starts_with("КРИТИЧНО"));
        assert!(summary(100.1).starts_with("Сенсор несправний"));
        assert!(summary(-0.1).starts_with("Сенсор несправний"));
        assert!(summary(f64::NAN).starts_with("Сенсор несправний"));
    }

    #[test]
    fn calibrated_value_is_none_when_any_level_is_missing() {
        assert_eq!(calibrated_value(&node(NodeState::Inactive)), None);
        assert_eq!(calibrated_value(&node_with_sensor(42.0, None)), None);
        assert_eq!(
            calibrated_value(&node_with_sensor(42.0, Some(-1.5))),
            Some(40.5)
        );
    }
}
