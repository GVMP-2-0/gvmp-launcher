use crate::model::Settings;
use crate::platform::{KnownDir, Platform, PlatformError};
use crate::winpath;

const VERBATIM_PREFIX: &str = "\\\\?\\";
const VERBATIM_SHARE_PREFIX: &str = "\\\\?\\UNC\\";

pub fn program_path(exe: &str) -> String {
    if let Some(share) = exe.strip_prefix(VERBATIM_SHARE_PREFIX) {
        return winpath::normalize(&format!("\\\\{share}"));
    }
    winpath::normalize(exe.strip_prefix(VERBATIM_PREFIX).unwrap_or(exe))
}

pub fn link_path(platform: &dyn Platform, name: &str) -> Option<String> {
    let desktop = platform.known_dir(KnownDir::Desktop)?;
    Some(winpath::join(&desktop, &format!("{name}.lnk")))
}

pub fn should_offer(platform: &dyn Platform, settings: &Settings, exe: &str, name: &str) -> bool {
    if settings.shortcut_offered {
        return false;
    }
    let (Some(desktop), Some(link)) = (
        platform.known_dir(KnownDir::Desktop),
        link_path(platform, name),
    ) else {
        return false;
    };
    let on_desktop = winpath::parent(&program_path(exe))
        .is_some_and(|folder| folder.eq_ignore_ascii_case(desktop.trim_end_matches('\\')));
    !on_desktop && !platform.file_exists(&link)
}

pub fn create(platform: &dyn Platform, exe: &str, name: &str) -> Result<(), PlatformError> {
    let link = link_path(platform, name)
        .ok_or_else(|| PlatformError::Failed("desktop folder not found".to_string()))?;
    platform.create_shortcut(&link, &program_path(exe), name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::{FakePlatform, DESKTOP};

    const NAME: &str = "GVMP Launcher";
    const EXE: &str = "C:\\Users\\Test\\Downloads\\GVMP-Launcher.exe";

    #[test]
    fn strips_the_long_path_prefix_from_the_program_path() {
        assert_eq!(program_path(&format!("\\\\?\\{EXE}")), EXE);
        assert_eq!(program_path(EXE), EXE);
    }

    #[test]
    fn keeps_a_network_location_usable_as_a_shortcut_target() {
        let share = "\\\\wsl.localhost\\Ubuntu\\home\\test\\GVMP-Launcher.exe";
        assert_eq!(
            program_path("\\\\?\\UNC\\wsl.localhost\\Ubuntu\\home\\test\\GVMP-Launcher.exe"),
            share
        );
        assert_eq!(program_path(share), share);

        let platform = FakePlatform::new();
        assert_eq!(
            create(
                &platform,
                "\\\\?\\UNC\\wsl.localhost\\Ubuntu\\home\\test\\GVMP-Launcher.exe",
                NAME
            ),
            Ok(())
        );
        assert_eq!(
            platform.calls(),
            vec![format!("shortcut:{DESKTOP}\\GVMP Launcher.lnk->{share}")]
        );
    }

    #[test]
    fn offers_a_shortcut_once_for_a_program_outside_the_desktop() {
        let platform = FakePlatform::new();
        let fresh = Settings::default();
        assert!(should_offer(&platform, &fresh, EXE, NAME));
        assert!(should_offer(
            &platform,
            &fresh,
            &format!("\\\\?\\{EXE}"),
            NAME
        ));

        let answered = Settings {
            shortcut_offered: true,
            ..Settings::default()
        };
        assert!(!should_offer(&platform, &answered, EXE, NAME));
    }

    #[test]
    fn does_not_offer_a_shortcut_that_would_be_pointless() {
        let fresh = Settings::default();
        let on_desktop = format!("{}\\GVMP-Launcher.exe", DESKTOP.to_ascii_uppercase());
        assert!(!should_offer(
            &FakePlatform::new(),
            &fresh,
            &on_desktop,
            NAME
        ));

        let existing = FakePlatform::new().file(&format!("{DESKTOP}\\GVMP Launcher.lnk"));
        assert!(!should_offer(&existing, &fresh, EXE, NAME));

        let no_desktop = FakePlatform::new().without_desktop();
        assert!(!should_offer(&no_desktop, &fresh, EXE, NAME));
    }

    #[test]
    fn creates_the_shortcut_on_the_desktop() {
        let platform = FakePlatform::new();
        assert_eq!(create(&platform, &format!("\\\\?\\{EXE}"), NAME), Ok(()));
        assert_eq!(
            platform.calls(),
            vec![format!("shortcut:{DESKTOP}\\GVMP Launcher.lnk->{EXE}")]
        );
        assert!(!should_offer(&platform, &Settings::default(), EXE, NAME));
    }

    #[test]
    fn reports_when_the_shortcut_cannot_be_created() {
        let refusing = FakePlatform::new().failing_shortcut();
        assert!(matches!(
            create(&refusing, EXE, NAME),
            Err(PlatformError::Failed(_))
        ));
        let no_desktop = FakePlatform::new().without_desktop();
        assert!(matches!(
            create(&no_desktop, EXE, NAME),
            Err(PlatformError::Failed(_))
        ));
        assert!(no_desktop.calls().is_empty());
    }
}
