use crate::{
    adapter::system::{OsRandom, SystemClock},
    service::auth::{AuthConfig, AuthPolicy, RemoteAuth},
};

impl RemoteAuth {
    pub fn system(config: AuthConfig, policy: AuthPolicy) -> Self {
        Self::new(SystemClock, OsRandom, config, policy)
    }
}
