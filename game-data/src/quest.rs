//! Quest IDs, flag IDs, conditions, etc.

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use strum::{EnumIter, FromRepr};

use crate::{
    lang::{Nameable, TextTable},
    IdInt,
};

#[derive(Serialize, Deserialize)]
pub struct QuestRegistry {
    quests: Vec<Quest>,
    dlc4_range: RangeInclusive<IdInt>,
}

#[derive(Serialize, Deserialize)]
pub struct QuestLang {
    pub text: TextTable,
}

#[derive(Serialize, Deserialize)]
pub struct Quest {
    pub id: IdInt,
    pub name_id: Option<IdInt>,
    pub flag: IdInt,
    pub purposes: Vec<QuestPurpose>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub struct QuestPurpose {
    pub id: IdInt,
    pub flag: IdInt,
    pub tasks: [Option<PurposeTask>; 4],
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
pub struct PurposeTask {
    pub id: IdInt,
    pub name_id: Option<IdInt>,
    pub task_type: TaskType,
    pub flag: IdInt,
    pub branch: u8,
}

#[derive(Serialize, Deserialize, FromRepr, Clone, Copy, PartialEq, EnumIter)]
pub enum QuestStatus {
    Unstarted = 0,
    InProgress = 1,
    CompletedA = 2,
    CompletedB = 3,
}

#[derive(Serialize, Deserialize, FromRepr, Clone, Copy, PartialEq)]
pub enum TaskType {
    Ask = 3,
    Battle = 0,
    Chase = 5,
    Collect = 7,
    Collepedia = 8,
    Condition = 11,
    Event = 2,
    Follow = 10,
    Gimmick = 9,
    Reach = 4,
    Request = 6,
    Talk = 1,
}

impl QuestRegistry {
    pub fn new(quests: Vec<Quest>, dlc4_range: RangeInclusive<IdInt>) -> Self {
        Self { quests, dlc4_range }
    }

    pub fn get(&self, id: IdInt) -> Option<&Quest> {
        id.checked_sub(1)
            .and_then(|id| self.quests.get(id as usize))
    }

    pub fn start(&self, dlc4: bool) -> IdInt {
        if dlc4 {
            *self.dlc4_range.start()
        } else {
            1
        }
    }

    pub fn end(&self, dlc4: bool) -> IdInt {
        if dlc4 {
            *self.dlc4_range.end()
        } else {
            self.dlc4_range.start().checked_sub(2).unwrap()
        }
    }

    pub fn s2e_range(&self) -> RangeInclusive<IdInt> {
        // after max dlc4 is a spacer, then switch 2 quests
        (*self.dlc4_range.end()).checked_add(2).unwrap()..=self.quests.len() as u32
    }
}

impl QuestLang {
    pub fn new(table: TextTable) -> Self {
        Self { text: table }
    }
}

impl TaskType {
    pub fn lang_id(&self) -> &str {
        match self {
            TaskType::Ask => "ask",
            TaskType::Battle => "battle",
            TaskType::Chase => "chase",
            TaskType::Collect => "collect",
            TaskType::Collepedia => "collepedia",
            TaskType::Condition => "condition",
            TaskType::Event => "event",
            TaskType::Follow => "follow",
            TaskType::Gimmick => "gimmick",
            TaskType::Reach => "reach",
            TaskType::Request => "request",
            TaskType::Talk => "talk",
        }
    }
}

impl Nameable for Quest {
    fn get_name<'l>(
        &self,
        language: &'l crate::LanguageData,
    ) -> Option<&'l crate::lang::TextEntry> {
        self.name_id.and_then(|id| language.quests.text.get(id))
    }
}

impl Nameable for PurposeTask {
    fn get_name<'l>(
        &self,
        language: &'l crate::LanguageData,
    ) -> Option<&'l crate::lang::TextEntry> {
        self.name_id.and_then(|id| language.quests.text.get(id))
    }
}
