//! The kinds of thing a Job holds an instance of, as the lifecycle that reads each is named.

pub const TICKET: &str = "ticket";
pub const PULL_REQUEST: &str = "pr";
pub const JOB: &str = "job";
pub const DEPLOY: &str = "deploy";
