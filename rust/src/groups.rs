//! Groups of profiles, and working out which profile comes next.
//!
//! A group is a named, ordered list of one device's profiles. The settings panel (ui/groups.js)
//! edits them and saves them in the plugin's global settings, so a group doesn't belong to any
//! button. This file only decides things; it never touches files or devices.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Renaming a field loses the groups people already made.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Group {
    pub id: String,
    pub name: String,
    /// The ID of the device the profiles belong to.
    pub device: String,
    /// Profile names, in the order "next" goes through them.
    pub profiles: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    #[default]
    Next,
    Previous,
}

/// The groups in the global settings. Entries that can't be used are left out.
pub fn read_groups(global: &Value) -> Vec<Group> {
    let mut ids = HashSet::new();
    let list = global.get("groups").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter_map(|entry| serde_json::from_value::<Group>(entry.clone()).ok())
        .filter(|group| !group.id.is_empty() && !group.device.is_empty() && ids.insert(group.id.clone()))
        .map(|mut group| {
            let mut names = HashSet::new();
            group.profiles.retain(|name| !name.is_empty() && names.insert(name.clone()));
            group
        })
        .collect()
}

/// Where people have been. It is saved, so it survives a restart.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct History {
    /// Group ID -> the last profile of that group the device was on.
    pub last_profile: HashMap<String, String>,
    /// Device ID -> the ID of the group used last on it.
    pub last_group: HashMap<String, String>,
}

impl History {
    /// Notes that a device is on a profile.
    pub fn visit(&mut self, groups: &[Group], device: &str, profile: &str) {
        let containing: Vec<&Group> = containing(groups, device, profile).collect();
        for group in &containing {
            self.last_profile.insert(group.id.clone(), profile.to_string());
        }
        // Moving within the group used last keeps it, even if the profile is in other groups too.
        let last = self.last_group.get(device);
        if let Some(first) = containing.first()
            && !containing.iter().any(|group| Some(&group.id) == last)
        {
            self.last_group.insert(device.to_string(), first.id.clone());
        }
    }

    pub fn use_group(&mut self, group: &Group) {
        self.last_group.insert(group.device.clone(), group.id.clone());
    }
}

fn containing<'a>(groups: &'a [Group], device: &'a str, profile: &'a str) -> impl Iterator<Item = &'a Group> {
    groups.iter().filter(move |group| group.device == device && group.profiles.iter().any(|name| name == profile))
}

/// The group for a button set to "Automatic": the one the device's current profile is in. If that
/// is several groups or none, the one used last on the device wins.
pub fn automatic_group<'a>(groups: &'a [Group], history: &History, device: &str, current: Option<&str>) -> Option<&'a Group> {
    let on_device: Vec<&Group> = groups.iter().filter(|group| group.device == device).collect();
    let holding: Vec<&Group> =
        on_device.iter().copied().filter(|group| current.is_some_and(|name| group.profiles.iter().any(|p| p == name))).collect();
    let candidates = if holding.is_empty() { on_device } else { holding };
    let last = history.last_group.get(device);
    candidates.iter().copied().find(|group| Some(&group.id) == last).or(candidates.first().copied())
}

/// The profile to switch to, or None if there is nowhere to go.
///
/// It continues from the current profile, or, when that isn't in the group, from the last profile
/// of the group the device was on. Profiles that no longer exist are skipped.
pub fn step(group: &Group, history: &History, current: Option<&str>, existing: &[String], direction: Direction) -> Option<String> {
    let count = group.profiles.len();
    let position = |name: &str| group.profiles.iter().position(|profile| profile == name);
    let start = current.and_then(position).or_else(|| history.last_profile.get(&group.id).and_then(|name| position(name)));
    (1..=count)
        .map(|n| match (direction, start) {
            (Direction::Next, Some(start)) => (start + n) % count,
            (Direction::Next, None) => n - 1,
            (Direction::Previous, Some(start)) => (start + count - n) % count,
            (Direction::Previous, None) => count - n,
        })
        .map(|index| &group.profiles[index])
        .find(|name| Some(name.as_str()) != current && existing.contains(name))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn group(id: &str, device: &str, profiles: &[&str]) -> Group {
        Group { id: id.into(), name: id.into(), device: device.into(), profiles: names(profiles) }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn unusable_groups_and_repeated_profiles_are_left_out() {
        let groups = read_groups(&json!({ "groups": [
            { "id": "a", "name": "Games", "device": "d1", "profiles": ["A", "B", "A", ""] },
            { "id": "a", "device": "d1" },
            { "id": "b" },
            "nonsense",
            { "id": "c", "device": "d1", "profiles": 5 },
        ] }));
        assert_eq!(groups, [Group { name: "Games".into(), ..group("a", "d1", &["A", "B"]) }]);
        assert!(read_groups(&json!({})).is_empty());
        assert!(read_groups(&Value::Null).is_empty());
    }

    #[test]
    fn stepping_goes_round_in_both_directions() {
        let g = group("g", "d", &["A", "B", "C"]);
        let all = names(&["A", "B", "C"]);
        let go = |from, direction| step(&g, &History::default(), Some(from), &all, direction).unwrap();
        assert_eq!(go("A", Direction::Next), "B");
        assert_eq!(go("C", Direction::Next), "A");
        assert_eq!(go("B", Direction::Previous), "A");
        assert_eq!(go("A", Direction::Previous), "C");
    }

    #[test]
    fn stepping_from_outside_continues_from_the_last_visited_profile() {
        let groups = [group("g", "d", &["A", "B", "C", "D", "E"])];
        let all = names(&["A", "B", "C", "D", "E", "3"]);
        let mut history = History::default();
        history.visit(&groups, "d", "C");
        history.visit(&groups, "d", "3");
        assert_eq!(step(&groups[0], &history, Some("3"), &all, Direction::Next).unwrap(), "D");
        assert_eq!(step(&groups[0], &history, Some("3"), &all, Direction::Previous).unwrap(), "B");
    }

    #[test]
    fn a_group_that_was_never_visited_starts_at_its_ends() {
        let g = group("g", "d", &["A", "B", "C"]);
        let all = names(&["A", "B", "C", "3"]);
        assert_eq!(step(&g, &History::default(), Some("3"), &all, Direction::Next).unwrap(), "A");
        assert_eq!(step(&g, &History::default(), None, &all, Direction::Previous).unwrap(), "C");
    }

    #[test]
    fn missing_profiles_are_skipped() {
        let g = group("g", "d", &["A", "B", "C"]);
        assert_eq!(step(&g, &History::default(), Some("A"), &names(&["A", "C"]), Direction::Next).unwrap(), "C");
        assert_eq!(step(&g, &History::default(), Some("A"), &names(&["A"]), Direction::Next), None);
        assert_eq!(step(&g, &History::default(), None, &[], Direction::Next), None);
        // The last visited profile was deleted since: carry on from where it was.
        let history = History { last_profile: [("g".into(), "B".into())].into(), ..Default::default() };
        assert_eq!(step(&g, &history, Some("3"), &names(&["A", "C", "3"]), Direction::Next).unwrap(), "C");
        assert_eq!(step(&group("e", "d", &[]), &History::default(), Some("A"), &names(&["A"]), Direction::Next), None);
    }

    #[test]
    fn automatic_uses_the_group_with_the_current_profile() {
        let groups = [group("one", "d", &["A", "B"]), group("two", "d", &["C", "B"]), group("other", "e", &["C"])];
        let pick = |history: &History, device, current| automatic_group(&groups, history, device, current).map(|g| g.id.as_str());
        let mut history = History::default();
        assert_eq!(pick(&history, "d", Some("C")), Some("two"));
        assert_eq!(pick(&history, "e", Some("C")), Some("other"));
        assert_eq!(pick(&history, "nothing", Some("C")), None);

        // B is in both groups: coming from C, the device is still in "two".
        history.visit(&groups, "d", "C");
        history.visit(&groups, "d", "B");
        assert_eq!(pick(&history, "d", Some("B")), Some("two"));
        // Outside every group: still the one used last.
        history.visit(&groups, "d", "X");
        assert_eq!(pick(&history, "d", Some("X")), Some("two"));
        history.visit(&groups, "d", "A");
        assert_eq!(pick(&history, "d", Some("B")), Some("one"));
        history.use_group(&groups[1]);
        assert_eq!(pick(&history, "d", Some("B")), Some("two"));
    }
}
