//! The backup leaves without the addresses of the webhooks: whoever has one can use it, and a copy gets shared. When it is put
//! back on the same computer, the rules that are still there lend theirs.

use crate::config::{Config, Rule};
use crate::profiles;
use crate::state::State;
use serde_json::Value;

/// Marks the rules that had one, to know that it is missing.
const REMOVED: &str = "webhook_removed";

/// `part`: some settings or a profile, which have their rules in the same place.
fn rules(part: &mut Value) -> impl Iterator<Item = &mut Value> {
    part.get_mut("rules").and_then(Value::as_array_mut).into_iter().flatten().filter(|r| r.is_object())
}

fn parts(copy: &mut Value) -> impl Iterator<Item = &mut Value> {
    copy.as_object_mut().into_iter().flatten().flat_map(|(name, v)| match (name.as_str(), v) {
        ("config", v) => vec![v],
        ("profiles", Value::Object(all)) => all.values_mut().collect(),
        _ => vec![],
    })
}

fn remove_webhooks(copy: &mut Value) {
    for rule in parts(copy).flat_map(rules).filter(|r| r["webhook"].as_str().is_some_and(|w| !w.is_empty())) {
        rule["webhook"] = "".into();
        rule[REMOVED] = true.into();
    }
}

/// How many rules are left without theirs. `known`: those on this computer.
fn return_webhooks(copy: &mut Value, known: &[Rule]) -> usize {
    let mut missing = 0;
    for rule in parts(copy).flat_map(rules).filter(|r| r[REMOVED] == true) {
        let same = |k: &&Rule| serde_json::from_value::<Rule>(rule.clone()).is_ok_and(|r| Rule { webhook: String::new(), ..(*k).clone() } == r);
        match known.iter().find(same) {
            Some(k) => rule["webhook"] = k.webhook.as_str().into(),
            None => missing += 1,
        }
    }
    missing
}

fn known(config: &Config, profiles: &Value) -> Vec<Rule> {
    let of_profiles = profiles.as_object().into_iter().flatten().filter_map(|(_, p)| p["rules"].as_array()).flatten();
    let of_profiles = of_profiles.filter_map(|r| serde_json::from_value(r.clone()).ok());
    config.rules.iter().cloned().chain(of_profiles).filter(|r: &Rule| !r.webhook.is_empty()).collect()
}

pub fn make(state: &State) -> Value {
    let mut copy = state.backup();
    copy["profiles"] = profiles::all();
    remove_webhooks(&mut copy);
    copy
}

/// The settings still have to be saved.
pub fn restore(mut copy: Value, state: &State) -> Result<(), (u16, String)> {
    let missing = return_webhooks(&mut copy, &known(&state.config(), &profiles::all()));
    let points = state.restore(&copy).map_err(|e| (400, e))?;
    profiles::restore(&copy["profiles"]).map_err(|e| (500, e))?;
    points.map_or(Ok(()), |p| crate::points::save(&p)).map_err(|e| (500, format!("Could not save: {e}")))?;
    if missing > 0 {
        state.notice("The copy does not carry the webhook addresses: type them again in your rules.");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn webhooks_do_not_leave_and_come_back_to_their_rule() {
        let rule = |filter: &str, webhook: &str| Rule { when: "chat".into(), filter: filter.into(), webhook: webhook.into(), ..Default::default() };
        let mine = Config { rules: vec![rule("!a", "https://x/secret1"), rule("!b", ""), rule("!c", "https://x/secret2")], ..Default::default() };
        let profiles = json!({"Singing": {"rules": [rule("!d", "https://x/secret3")]}, "Empty": {}});
        let mut copy = json!({"config": mine, "profiles": profiles});
        remove_webhooks(&mut copy);
        assert!(!copy.to_string().contains("secret"));
        // On the same computer, everything as it was.
        let mut back = copy.clone();
        assert_eq!(return_webhooks(&mut back, &known(&mine, &profiles)), 0);
        assert_eq!(serde_json::from_value::<Config>(back["config"].clone()).unwrap().rules, mine.rules);
        assert_eq!(back["profiles"]["Singing"]["rules"][0]["webhook"], "https://x/secret3");
        // On another one, or if the rule is now something else, it is not guessed.
        let mut back = copy.clone();
        let changed = Config { rules: vec![rule("!a", "https://x/new"), Rule { cost: 5, ..rule("!c", "https://x/other") }], ..Default::default() };
        assert_eq!(return_webhooks(&mut back, &known(&changed, &Value::Null)), 2);
        assert_eq!((&back["config"]["rules"][0]["webhook"], &back["config"]["rules"][2]["webhook"]), (&json!("https://x/new"), &json!("")));
        // Copies made before, or without profiles.
        let mut old = json!({"config": mine, "profiles": null});
        assert_eq!((return_webhooks(&mut old, &[]), &old["config"]["rules"][0]["webhook"]), (0, &json!("https://x/secret1")));
        remove_webhooks(&mut json!(7));
    }
}
