use crate::error::{LauncherError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Install,
    PrepareShaders,
    PreparePipelines,
    Play,
    Update,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InstallationStatus {
    #[default]
    NotInstalled,
    Ready,
    NeedsRepair,
}

#[derive(Debug, Default)]
pub struct AppState {
    installation: InstallationStatus,
    active: Option<Operation>,
    last_failure: Option<String>,
}

impl AppState {
    /// Called with an installation status established by validation.
    pub fn new(installation: InstallationStatus) -> Self {
        Self {
            installation,
            ..Self::default()
        }
    }

    pub fn installation(&self) -> InstallationStatus {
        self.installation
    }

    pub fn active_operation(&self) -> Option<Operation> {
        self.active
    }

    pub fn last_failure(&self) -> Option<&str> {
        self.last_failure.as_deref()
    }

    pub fn low_resource_mode(&self) -> bool {
        self.active == Some(Operation::Play)
    }

    pub fn begin(&mut self, operation: Operation) -> Result<()> {
        if let Some(active) = self.active {
            return Err(LauncherError::Busy(active));
        }
        if operation != Operation::Install && self.installation != InstallationStatus::Ready {
            return Err(LauncherError::InstallationNotReady(operation));
        }
        self.active = Some(operation);
        self.last_failure = None;
        if operation == Operation::Install {
            self.installation = InstallationStatus::NeedsRepair;
        }
        Ok(())
    }

    pub fn complete(
        &mut self,
        operation: Operation,
        outcome: std::result::Result<(), String>,
    ) -> Result<()> {
        if self.active != Some(operation) {
            return Err(LauncherError::UnexpectedCompletion(operation));
        }
        self.active = None;
        match outcome {
            Ok(()) => {
                if operation == Operation::Install {
                    self.installation = InstallationStatus::Ready;
                }
            }
            Err(message) => {
                self.last_failure = Some(message);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installation_failure_cannot_be_presented_as_ready_and_can_be_retried() {
        let mut state = AppState::default();
        state.begin(Operation::Install).unwrap();
        state
            .complete(Operation::Install, Err("Download interrompido".into()))
            .unwrap();
        assert_eq!(state.installation(), InstallationStatus::NeedsRepair);
        assert!(matches!(
            state.begin(Operation::Play),
            Err(LauncherError::InstallationNotReady(_))
        ));
        state.begin(Operation::Install).unwrap();
        state.complete(Operation::Install, Ok(())).unwrap();
        assert_eq!(state.installation(), InstallationStatus::Ready);
        assert_eq!(state.last_failure(), None);
    }

    #[test]
    fn playing_blocks_conflicting_operations_and_enables_low_resource_mode() {
        let mut state = AppState::new(InstallationStatus::Ready);
        state.begin(Operation::Play).unwrap();
        assert!(state.low_resource_mode());
        assert!(matches!(
            state.begin(Operation::Update),
            Err(LauncherError::Busy(Operation::Play))
        ));
        assert!(matches!(
            state.begin(Operation::PrepareShaders),
            Err(LauncherError::Busy(Operation::Play))
        ));
        state.complete(Operation::Play, Ok(())).unwrap();
        assert!(!state.low_resource_mode());
        state.begin(Operation::Update).unwrap();
    }

    #[test]
    fn unrelated_completion_keeps_the_active_operation() {
        let mut state = AppState::new(InstallationStatus::Ready);
        state.begin(Operation::PrepareShaders).unwrap();
        assert!(matches!(
            state.complete(Operation::Update, Ok(())),
            Err(LauncherError::UnexpectedCompletion(_))
        ));
        assert_eq!(state.active_operation(), Some(Operation::PrepareShaders));
    }

    #[test]
    fn game_failure_preserves_a_valid_installation() {
        let mut state = AppState::new(InstallationStatus::Ready);
        state.begin(Operation::Play).unwrap();
        state
            .complete(Operation::Play, Err("Processo encerrado com erro".into()))
            .unwrap();
        assert_eq!(state.installation(), InstallationStatus::Ready);
        assert!(state.last_failure().is_some());
        assert!(!state.low_resource_mode());
    }
}
