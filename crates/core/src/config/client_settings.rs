use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;
use serde_json::Value;

type Pools = BTreeMap<String, u32>;

static POOL_LIMITS: LazyLock<Pools> = LazyLock::new(|| {
    serde_json::from_str(include_str!("pool_limits.json")).expect("invalid FiveM pool limits")
});

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClientSettings {
    pub game_build: u32,
    pub default_build: u32,
    pub pure_level: u8,
    pub pool_sizes_increase: Pools,
}

fn number(value: &Value) -> Option<u32> {
    match value {
        Value::String(s) if s.bytes().all(|b| b.is_ascii_digit()) => s.parse().ok(),
        Value::Number(n) => n.as_u64()?.try_into().ok(),
        _ => None,
    }
}

impl ClientSettings {
    pub fn from_info_json(bytes: &[u8]) -> Option<Self> {
        let info: Value = serde_json::from_slice(bytes).ok()?;
        let vars = info.get("vars")?.as_object()?;
        let game_build = match number(vars.get("sv_enforceGameBuild")?)? {
            3717 => 3751,
            build => build,
        };
        let default_build = match vars.get("sv_defaultGameBuild") {
            Some(value) => number(value)?,
            None if vars.get("sv_replaceExeToSwitchBuilds")?.as_str() == Some("true") => game_build,
            None => return None,
        };
        let pure_level = u8::try_from(number(vars.get("sv_pureLevel")?)?)
            .ok()?
            .max(1);
        let pool_sizes_increase = match vars.get("sv_poolSizesIncrease")? {
            Value::String(raw) if raw.is_empty() => Pools::new(),
            Value::String(raw) => serde_json::from_str(raw).ok()?,
            value @ Value::Object(_) => serde_json::from_value(value.clone()).ok()?,
            _ => return None,
        };
        let settings = Self {
            game_build,
            default_build,
            pure_level,
            pool_sizes_increase,
        };
        settings.valid().then_some(settings)
    }

    fn valid(&self) -> bool {
        (1604..=9999).contains(&self.game_build)
            && (3258..=9999).contains(&self.default_build)
            && matches!(self.pure_level, 1 | 2)
            && self.pool_sizes_increase.iter().all(|(name, size)| {
                *size > 0 && POOL_LIMITS.get(name).is_some_and(|max| size <= max)
            })
    }

    pub fn ini_entries(&self) -> Option<[(&'static str, String); 4]> {
        if !self.valid() {
            return None;
        }
        let pools = serde_json::to_string(&self.pool_sizes_increase).ok()?;
        if pools.len() >= 2048 {
            return None;
        }
        Some([
            ("SavedBuildNumber", self.game_build.to_string()),
            ("DefaultBuild", self.default_build.to_string()),
            ("PureLevel", self.pure_level.to_string()),
            ("PoolSizesIncrease", pools),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info() -> Value {
        json!({"vars": {
            "sv_enforceGameBuild": "3751",
            "sv_defaultGameBuild": "3889",
            "sv_pureLevel": "1",
            "sv_poolSizesIncrease": "{\"FragmentStore\":30000}",
            "sv_replaceExeToSwitchBuilds": "false",
            "IVPath": "ignored"
        }})
    }

    fn parse(value: &Value) -> Option<ClientSettings> {
        ClientSettings::from_info_json(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn reads_the_four_game_settings_and_resolves_legacy_builds() {
        let mut data = info();
        let profile = parse(&data).unwrap();
        assert_eq!(profile.game_build, 3751);
        assert_eq!(profile.default_build, 3889);
        assert_eq!(profile.pure_level, 1);
        assert_eq!(profile.pool_sizes_increase["FragmentStore"], 30000);
        data["vars"]["sv_enforceGameBuild"] = json!(3717);
        data["vars"]["sv_pureLevel"] = json!(0);
        assert_eq!(parse(&data), Some(profile));
        data["vars"]
            .as_object_mut()
            .unwrap()
            .remove("sv_defaultGameBuild");
        assert_eq!(parse(&data), None);
        data["vars"]["sv_replaceExeToSwitchBuilds"] = json!("true");
        assert_eq!(parse(&data).unwrap().default_build, 3751);
    }

    #[test]
    fn an_explicitly_empty_pool_list_removes_previous_increases() {
        let mut data = info();
        for empty in [json!(""), json!("{}"), json!({})] {
            data["vars"]["sv_poolSizesIncrease"] = empty;
            assert_eq!(parse(&data).unwrap().ini_entries().unwrap()[3].1, "{}");
        }
    }

    #[test]
    fn rejects_the_whole_profile_if_a_field_is_missing_or_invalid() {
        for field in [
            "sv_enforceGameBuild",
            "sv_defaultGameBuild",
            "sv_pureLevel",
            "sv_poolSizesIncrease",
        ] {
            let mut data = info();
            data["vars"].as_object_mut().unwrap().remove(field);
            assert_eq!(parse(&data), None);
        }
        for (field, invalid) in [
            ("sv_enforceGameBuild", json!("3751\nIVPath=D:")),
            ("sv_enforceGameBuild", json!(99999)),
            ("sv_defaultGameBuild", json!(0)),
            ("sv_pureLevel", json!(3)),
            ("sv_pureLevel", json!(-1)),
            ("sv_poolSizesIncrease", json!("{oops")),
            ("sv_poolSizesIncrease", json!({"FragmentStore":30001})),
            (
                "sv_poolSizesIncrease",
                json!({"FragmentStore":10,"Other":1}),
            ),
            ("sv_poolSizesIncrease", json!({"TxdStore":0})),
        ] {
            let mut data = info();
            data["vars"][field] = invalid;
            assert_eq!(parse(&data), None);
        }
    }
}
