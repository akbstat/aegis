//! The kinds of work an agent mission covers.

use std::str::FromStr;

use super::error::DomainError;

/// The kind of work an agent mission covers.
///
/// The kinds are finer than the kinds a *mission* covers. A mission
/// covers CRF work, SDTM work, ADaM work or TFL work; an agent
/// mission says which of those families it is in and, for SDTM and
/// ADaM, which half of it — because writing a specification and
/// writing the programs that follow it are different work, done from
/// different prompts, and the agent is set to one of them at a time.
///
/// So there is no plain "sdtm" agent mission: an SDTM agent mission is
/// either a specification or a programming job, and an ADaM agent
/// mission is likewise one or the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgentMissionKind {
    Crf,
    SdtmSpec,
    SdtmProgramming,
    AdamSpec,
    AdamProgramming,
    Tfl,
}

impl AgentMissionKind {
    /// The kind as it is written down: in the database column, and on
    /// the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            AgentMissionKind::Crf => "crf",
            AgentMissionKind::SdtmSpec => "sdtm_spec",
            AgentMissionKind::SdtmProgramming => "sdtm_programming",
            AgentMissionKind::AdamSpec => "adam_spec",
            AgentMissionKind::AdamProgramming => "adam_programming",
            AgentMissionKind::Tfl => "tfl",
        }
    }
}

impl std::fmt::Display for AgentMissionKind {
    /// The kind as it is spelled on the wire, so that an error naming
    /// it names the thing a caller would type.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AgentMissionKind {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "crf" => Ok(AgentMissionKind::Crf),
            "sdtm_spec" => Ok(AgentMissionKind::SdtmSpec),
            "sdtm_programming" => Ok(AgentMissionKind::SdtmProgramming),
            "adam_spec" => Ok(AgentMissionKind::AdamSpec),
            "adam_programming" => Ok(AgentMissionKind::AdamProgramming),
            "tfl" => Ok(AgentMissionKind::Tfl),
            other => Err(DomainError::UnknownAgentMissionKind(other.to_string())),
        }
    }
}

impl TryFrom<&str> for AgentMissionKind {
    type Error = DomainError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        value.parse()
    }
}
