//! One registry for launch, travel, room construction and save namespaces.
use crate::{api::Room, room};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Map {
    #[default]
    Block,
    Foundry,
    Terminal,
    Resort,
    Concrete,
}

impl Map {
    pub const ALL: [Self; 5] = [
        Self::Block,
        Self::Foundry,
        Self::Terminal,
        Self::Resort,
        Self::Concrete,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Foundry => "foundry",
            Self::Terminal => "terminal",
            Self::Resort => "resort",
            Self::Concrete => "concrete",
        }
    }
    pub fn label(self) -> String {
        self.id().to_ascii_uppercase()
    }
    pub fn title(self) -> String {
        format!("HARD RESET  /  {}", self.label())
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Block => "Apartment complex",
            Self::Foundry => "Industrial district",
            Self::Terminal => "Airport",
            Self::Resort => "Mountain resort",
            Self::Concrete => "Underground city",
        }
    }
    pub fn build(self) -> Room {
        match self {
            Self::Block => room::build(),
            Self::Foundry => room::atlas::foundry(),
            Self::Terminal => room::atlas::terminal(),
            Self::Resort => room::nord::resort(),
            Self::Concrete => room::nord::concrete(),
        }
    }
    pub fn parse(args: &[String]) -> Result<Option<Self>, String> {
        let usage = "usage: hard-reset [--map block|foundry|terminal|resort|concrete]";
        let value = match args {
            [] => return Ok(None),
            [flag, name] if flag == "--map" => name.as_str(),
            [arg] => arg.strip_prefix("--map=").ok_or(usage)?,
            _ => return Err(usage.into()),
        };
        Self::ALL
            .into_iter()
            .find(|m| value.eq_ignore_ascii_case(m.id()))
            .map(Some)
            .ok_or_else(|| format!("Unknown map {value:?}; {usage}"))
    }
    pub fn manual(self) -> String {
        format!("maps/{}/manual.ron", self.id())
    }
    pub fn auto(self, slot: bool) -> String {
        format!("maps/{}/auto-{}.ron", self.id(), u8::from(slot))
    }
}
