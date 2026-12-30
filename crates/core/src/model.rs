use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentId {
    Gta,
    Fivem,
    Teamspeak,
    VoicePlugin,
    Discord,
}

impl ComponentId {
    pub const ALL: [ComponentId; 5] = [
        ComponentId::Gta,
        ComponentId::Fivem,
        ComponentId::Teamspeak,
        ComponentId::VoicePlugin,
        ComponentId::Discord,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ready,
    Missing,
    ActionRequired,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    EnhancedOnly,
    NeedsFirstRun,
    SetupRunning,
    #[serde(rename = "needs_64_bit")]
    Needs64Bit,
    NeedsTeamspeak,
    VoiceUpdateAvailable,
    VoiceVersionUnknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Install,
    FirstRun,
    PickFolder,
    OpenSteam,
    OpenEpic,
    OpenRockstar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VoiceVersion {
    pub installed: Option<String>,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComponentState {
    pub id: ComponentId,
    pub status: Status,
    pub reason: Option<Reason>,
    pub detail: Option<String>,
    pub actions: Vec<Action>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_version: Option<VoiceVersion>,
}

impl ComponentState {
    pub fn ready(id: ComponentId, detail: impl Into<String>) -> Self {
        Self {
            id,
            status: Status::Ready,
            reason: None,
            detail: Some(detail.into()),
            actions: Vec::new(),
            voice_version: None,
        }
    }

    pub fn missing(id: ComponentId, actions: Vec<Action>) -> Self {
        Self {
            id,
            status: Status::Missing,
            reason: None,
            detail: None,
            actions,
            voice_version: None,
        }
    }

    pub fn action_required(id: ComponentId, reason: Reason, actions: Vec<Action>) -> Self {
        Self {
            id,
            status: Status::ActionRequired,
            reason: Some(reason),
            detail: None,
            actions,
            voice_version: None,
        }
    }

    pub fn blocked(id: ComponentId, reason: Reason) -> Self {
        Self {
            id,
            status: Status::Blocked,
            reason: Some(reason),
            detail: None,
            actions: Vec::new(),
            voice_version: None,
        }
    }

    pub fn is_ready(&self) -> bool {
        self.status == Status::Ready
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LauncherState {
    pub components: Vec<ComponentState>,
    pub can_play: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub gta_path: Option<String>,
    pub close_on_play: bool,
    pub auto_rejoin: bool,
    pub shortcut_offered: bool,
}

impl Settings {
    pub fn follows_session(&self) -> bool {
        self.auto_rejoin && !self.close_on_play
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkKey {
    Website,
    Discord,
    Help,
    Ticket,
    Connections,
    Download,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_profiles_require_opt_in_and_keep_existing_rejoin_preferences() {
        assert!(!Settings::default().follows_session());
        let existing: Settings = serde_json::from_str(r#"{"auto_rejoin":true}"#).unwrap();
        assert!(existing.follows_session());
    }
}
