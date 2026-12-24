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
///
/// The assignment is the one kind that is not a family of work. It is
/// the work of changing who is on a mission, and it is the one kind
/// whose mission code names what the work applies to rather than one
/// piece of work: an assignment named "crf" says "change who is on
/// that project's CRF missions". The code is free text — nothing
/// interprets it yet, because the agent that will is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgentMissionKind {
    Crf,
    SdtmSpec,
    SdtmProgramming,
    AdamSpec,
    AdamProgramming,
    Tfl,
    /// The work of changing who is on a mission.
    Assignment,
}

impl AgentMissionKind {
    /// Every kind, in the order the set is ordered.
    ///
    /// The set is ordered because the order is the listing order: the
    /// agent missions of a project are sorted by project, then kind,
    /// then code, and a kind's place in the set is its place in the
    /// list.
    ///
    /// The kinds are named in more than one place in this file — the
    /// enum names them, this list holds them, and the spelling of
    /// each is written out twice more. This list is the one the tests
    /// that pin the kinds and the schema that has to agree with them
    /// read, so that the kinds the domain knows and the kinds the
    /// database allows are one set. A kind added to the enum goes here
    /// too: Rust cannot ask an enum how many variants it has, so
    /// nothing but this list joins the two.
    pub const ALL: &'static [Self] = &[
        Self::Crf,
        Self::SdtmSpec,
        Self::SdtmProgramming,
        Self::AdamSpec,
        Self::AdamProgramming,
        Self::Tfl,
        Self::Assignment,
    ];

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
            AgentMissionKind::Assignment => "assignment",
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
            "assignment" => Ok(AgentMissionKind::Assignment),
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
