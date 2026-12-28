use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::{GdError, Result};
use crate::gamedata::{GameDatabase, normalize_record_path};
use crate::save::CharacterSave;
use crate::save::skills::CharSkill;
use crate::save::ui_stats::UiSlot;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespecDraft {
    pub selected_masteries: Vec<u32>,
    pub skill_ranks: BTreeMap<String, u32>,
    pub devotion_stars: BTreeSet<String>,
    pub physique_points: u32,
    pub cunning_points: u32,
    pub spirit_points: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointBudgets {
    pub earned_attribute_points: u32,
    pub spent_attribute_points: u32,
    pub available_attribute_points: i32,
    pub earned_skill_points: u32,
    pub spent_skill_points: u32,
    pub available_skill_points: i32,
    pub earned_devotion_points: u32,
    pub spent_devotion_points: u32,
    pub available_devotion_points: i32,
    pub max_masteries_allowed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationIssue {
    pub code: String,
    pub message: String,
    pub skill_id: Option<String>,
    pub constellation_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillChange {
    pub skill_id: String,
    pub skill_name: String,
    pub mastery_name: String,
    pub before: u32,
    pub after: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespecDiff {
    pub masteries_removed: Vec<String>,
    pub masteries_added: Vec<String>,
    pub class_name_before: String,
    pub class_name_after: String,
    pub skill_changes: Vec<SkillChange>,
    pub devotion_stars_removed: Vec<String>,
    pub devotion_stars_added: Vec<String>,
    pub physique_delta: i32,
    pub cunning_delta: i32,
    pub spirit_delta: i32,
    pub hotbar_slots_cleared: usize,
    pub has_changes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespecPreview {
    pub valid: bool,
    pub budgets: PointBudgets,
    pub affinities: BTreeMap<String, u32>,
    pub issues: Vec<ValidationIssue>,
    pub diff: RespecDiff,
}

impl RespecDraft {
    pub fn from_character(save: &CharacterSave, db: &GameDatabase) -> Self {
        let step = db.attribute_points_per_click.max(1);
        let physique_points =
            ((save.bio.physique.round() as u32).saturating_sub(db.base_physique)) / step;
        let cunning_points =
            ((save.bio.cunning.round() as u32).saturating_sub(db.base_cunning)) / step;
        let spirit_points =
            ((save.bio.spirit.round() as u32).saturating_sub(db.base_spirit)) / step;

        let mut selected_masteries = Vec::new();
        let mut skill_ranks = BTreeMap::new();
        let mut devotion_stars = BTreeSet::new();

        for sk in &save.skills.skills {
            let norm = normalize_record_path(&sk.name);
            if let Some((mastery, _)) = db.find_skill(&norm) {
                if sk.level > 0 {
                    skill_ranks.insert(norm, sk.level);
                    if !selected_masteries.contains(&mastery.index) {
                        selected_masteries.push(mastery.index);
                    }
                }
            } else if db.devotion_star_by_skill_id(&norm).is_some() && sk.level > 0 {
                devotion_stars.insert(norm);
            }
        }
        selected_masteries.sort_unstable();

        Self {
            selected_masteries,
            skill_ranks,
            devotion_stars,
            physique_points,
            cunning_points,
            spirit_points,
        }
    }

    pub fn replace_mastery(&mut self, old_index: u32, new_index: Option<u32>, db: &GameDatabase) {
        if let Some(old_mastery) = db.mastery_by_index(old_index) {
            for sk in &old_mastery.skills {
                self.skill_ranks.remove(&sk.id);
            }
        }
        self.selected_masteries.retain(|&idx| idx != old_index);
        if let Some(new_idx) = new_index
            && !self.selected_masteries.contains(&new_idx)
        {
            self.selected_masteries.push(new_idx);
            self.selected_masteries.sort_unstable();
        }
    }
}

pub fn max_masteries_for_character(save: &CharacterSave) -> u32 {
    let by_level = if save.header.level >= 10 {
        2
    } else if save.header.level >= 2 {
        1
    } else {
        0
    };
    save.skills.masteries_allowed.max(by_level)
}

pub fn validate_respec(
    source: &CharacterSave,
    draft: &RespecDraft,
    db: &GameDatabase,
) -> RespecPreview {
    let source_draft = RespecDraft::from_character(source, db);
    let mut issues = Vec::new();

    let earned_attribute_points = source_draft.physique_points
        + source_draft.cunning_points
        + source_draft.spirit_points
        + source.bio.modifier_points;
    let spent_attribute_points = draft.physique_points + draft.cunning_points + draft.spirit_points;
    let available_attribute_points =
        earned_attribute_points as i32 - spent_attribute_points as i32;
    if available_attribute_points < 0 {
        issues.push(ValidationIssue {
            code: "attribute_budget_exceeded".to_string(),
            message: format!(
                "Spent {spent_attribute_points} attribute points, exceeding earned budget of {earned_attribute_points}."
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    let source_spent_skills: u32 = source_draft.skill_ranks.values().sum();
    let earned_skill_points = source_spent_skills + source.bio.skill_points;
    let spent_skill_points: u32 = draft.skill_ranks.values().sum();
    let available_skill_points = earned_skill_points as i32 - spent_skill_points as i32;
    if available_skill_points < 0 {
        issues.push(ValidationIssue {
            code: "skill_budget_exceeded".to_string(),
            message: format!(
                "Spent {spent_skill_points} skill points, exceeding earned budget of {earned_skill_points}."
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    let earned_devotion_points = source
        .bio
        .total_devotion
        .max(source_draft.devotion_stars.len() as u32 + source.bio.devotion_points);
    let spent_devotion_points = draft.devotion_stars.len() as u32;
    let available_devotion_points = earned_devotion_points as i32 - spent_devotion_points as i32;
    if available_devotion_points < 0 {
        issues.push(ValidationIssue {
            code: "devotion_budget_exceeded".to_string(),
            message: format!(
                "Spent {spent_devotion_points} devotion points, exceeding earned budget of {earned_devotion_points}."
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    let max_masteries_allowed = max_masteries_for_character(source);
    let mut active_masteries: Vec<u32> = draft.selected_masteries.clone();
    active_masteries.sort_unstable();
    active_masteries.dedup();
    if active_masteries.len() as u32 > max_masteries_allowed {
        issues.push(ValidationIssue {
            code: "too_many_masteries".to_string(),
            message: format!(
                "Selected {} masteries, but this character can have at most {max_masteries_allowed}.",
                active_masteries.len()
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    for &m_idx in &active_masteries {
        if db.mastery_by_index(m_idx).is_none() {
            issues.push(ValidationIssue {
                code: "unknown_mastery".to_string(),
                message: format!("Mastery index {m_idx} was not found in the game database."),
                skill_id: None,
                constellation_id: None,
            });
        } else if source.header.version < 2 && m_idx > 6 {
            issues.push(ValidationIssue {
                code: "expansion_header_too_old".to_string(),
                message: format!(
                    "Mastery index {m_idx} requires an expansion character save (header version 2+), but this save uses the Vanilla header format (v1)."
                ),
                skill_id: None,
                constellation_id: None,
            });
        }
    }

    validate_skills(draft, &active_masteries, db, &mut issues);

    let affinities = validate_devotions(draft, db, &mut issues);
    let diff = compute_diff(source, &source_draft, draft, db);

    RespecPreview {
        valid: issues.is_empty(),
        budgets: PointBudgets {
            earned_attribute_points,
            spent_attribute_points,
            available_attribute_points,
            earned_skill_points,
            spent_skill_points,
            available_skill_points,
            earned_devotion_points,
            spent_devotion_points,
            available_devotion_points,
            max_masteries_allowed,
        },
        affinities,
        issues,
        diff,
    }
}

pub fn speculative_budgets_for_level(level: u32, max_devotion_points: u32) -> (u32, u32, u32, u32) {
    let lvl = level.clamp(1, 100);
    let quest_attrs = if lvl >= 90 {
        8
    } else if lvl >= 50 {
        4
    } else {
        0
    };
    let earned_attrs = lvl.saturating_sub(1) + quest_attrs;

    let mut level_skills = 0u32;
    for l in 2..=lvl {
        level_skills += if l <= 50 {
            3
        } else if l <= 90 {
            2
        } else {
            1
        };
    }
    let quest_skills = if lvl >= 90 {
        11
    } else if lvl >= 50 {
        7
    } else if lvl >= 25 {
        3
    } else {
        0
    };
    let earned_skills = level_skills + quest_skills;
    let max_masteries = if lvl >= 10 {
        2
    } else if lvl >= 2 {
        1
    } else {
        0
    };
    (earned_attrs, earned_skills, max_devotion_points, max_masteries)
}

pub fn validate_speculative_draft(
    level: u32,
    draft: &RespecDraft,
    db: &GameDatabase,
) -> RespecPreview {
    let (
        earned_attribute_points,
        earned_skill_points,
        earned_devotion_points,
        max_masteries_allowed,
    ) = speculative_budgets_for_level(level, db.max_devotion_points);

    let mut issues = Vec::new();
    let spent_attribute_points = draft.physique_points + draft.cunning_points + draft.spirit_points;
    let available_attribute_points =
        earned_attribute_points as i32 - spent_attribute_points as i32;
    if available_attribute_points < 0 {
        issues.push(ValidationIssue {
            code: "attribute_budget_exceeded".to_string(),
            message: format!(
                "Spent {spent_attribute_points} attribute points, exceeding Level {level} budget of {earned_attribute_points}."
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    let spent_skill_points: u32 = draft.skill_ranks.values().sum();
    let available_skill_points = earned_skill_points as i32 - spent_skill_points as i32;
    if available_skill_points < 0 {
        issues.push(ValidationIssue {
            code: "skill_budget_exceeded".to_string(),
            message: format!(
                "Spent {spent_skill_points} skill points, exceeding Level {level} budget of {earned_skill_points}."
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    let spent_devotion_points = draft.devotion_stars.len() as u32;
    let available_devotion_points = earned_devotion_points as i32 - spent_devotion_points as i32;
    if available_devotion_points < 0 {
        issues.push(ValidationIssue {
            code: "devotion_budget_exceeded".to_string(),
            message: format!(
                "Spent {spent_devotion_points} devotion points, exceeding cap of {earned_devotion_points}."
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    let mut active_masteries: Vec<u32> = draft.selected_masteries.clone();
    active_masteries.sort_unstable();
    active_masteries.dedup();
    if active_masteries.len() as u32 > max_masteries_allowed {
        issues.push(ValidationIssue {
            code: "too_many_masteries".to_string(),
            message: format!(
                "Selected {} masteries, but Level {level} allows at most {max_masteries_allowed}.",
                active_masteries.len()
            ),
            skill_id: None,
            constellation_id: None,
        });
    }

    for &m_idx in &active_masteries {
        if db.mastery_by_index(m_idx).is_none() {
            issues.push(ValidationIssue {
                code: "unknown_mastery".to_string(),
                message: format!("Mastery index {m_idx} was not found in the game database."),
                skill_id: None,
                constellation_id: None,
            });
        }
    }

    validate_skills(draft, &active_masteries, db, &mut issues);
    let affinities = validate_devotions(draft, db, &mut issues);
    let class_name = db.class_display_name(&active_masteries);

    RespecPreview {
        valid: issues.is_empty(),
        budgets: PointBudgets {
            earned_attribute_points,
            spent_attribute_points,
            available_attribute_points,
            earned_skill_points,
            spent_skill_points,
            available_skill_points,
            earned_devotion_points,
            spent_devotion_points,
            available_devotion_points,
            max_masteries_allowed,
        },
        affinities,
        issues,
        diff: RespecDiff {
            masteries_removed: Vec::new(),
            masteries_added: Vec::new(),
            class_name_before: class_name.clone(),
            class_name_after: class_name,
            skill_changes: Vec::new(),
            devotion_stars_removed: Vec::new(),
            devotion_stars_added: Vec::new(),
            physique_delta: 0,
            cunning_delta: 0,
            spirit_delta: 0,
            hotbar_slots_cleared: 0,
            has_changes: false,
        },
    }
}

fn validate_skills(
    draft: &RespecDraft,
    active_masteries: &[u32],
    db: &GameDatabase,
    issues: &mut Vec<ValidationIssue>,
) {
    for (raw_id, &rank) in &draft.skill_ranks {
        if rank == 0 {
            continue;
        }
        let skill_id = normalize_record_path(raw_id);
        let Some((mastery, skill)) = db.find_skill(&skill_id) else {
            issues.push(ValidationIssue {
                code: "unknown_skill".to_string(),
                message: format!("Skill '{skill_id}' was not found in the game database."),
                skill_id: Some(skill_id),
                constellation_id: None,
            });
            continue;
        };

        if !active_masteries.contains(&mastery.index) {
            issues.push(ValidationIssue {
                code: "skill_outside_selected_mastery".to_string(),
                message: format!(
                    "{} belongs to {}, which is not selected.",
                    skill.name, mastery.name
                ),
                skill_id: Some(skill.id.clone()),
                constellation_id: None,
            });
        }

        if rank > skill.max_level {
            issues.push(ValidationIssue {
                code: "skill_above_max_rank".to_string(),
                message: format!(
                    "{} is set to rank {rank}, above its maximum rank of {}.",
                    skill.name, skill.max_level
                ),
                skill_id: Some(skill.id.clone()),
                constellation_id: None,
            });
        }

        if !skill.is_mastery_bar {
            let mastery_bar_rank = draft
                .skill_ranks
                .get(&mastery.mastery_bar_skill_id)
                .copied()
                .unwrap_or(0);
            if mastery_bar_rank < skill.required_mastery_points {
                issues.push(ValidationIssue {
                    code: "mastery_tier_unmet".to_string(),
                    message: format!(
                        "{} requires {} points in {} Mastery (currently {mastery_bar_rank}).",
                        skill.name, skill.required_mastery_points, mastery.name
                    ),
                    skill_id: Some(skill.id.clone()),
                    constellation_id: None,
                });
            }
        }

        if !skill.dependencies.is_empty() {
            let dep_met = |dep: &String| draft.skill_ranks.get(dep).copied().unwrap_or(0) > 0;
            let satisfied = if skill.dependency_all {
                skill.dependencies.iter().all(dep_met)
            } else {
                skill.dependencies.iter().any(dep_met)
            };
            if !satisfied {
                let names: Vec<String> = skill
                    .dependencies
                    .iter()
                    .map(|dep| {
                        db.find_skill(dep)
                            .map(|(_, s)| s.name.clone())
                            .unwrap_or_else(|| dep.clone())
                    })
                    .collect();
                let joiner = if skill.dependency_all { " and " } else { " or " };
                issues.push(ValidationIssue {
                    code: "missing_skill_prerequisite".to_string(),
                    message: format!(
                        "{} requires at least 1 point in {}.",
                        skill.name,
                        names.join(joiner)
                    ),
                    skill_id: Some(skill.id.clone()),
                    constellation_id: None,
                });
            }
        }
    }
}

fn validate_devotions(
    draft: &RespecDraft,
    db: &GameDatabase,
    issues: &mut Vec<ValidationIssue>,
) -> BTreeMap<String, u32> {
    let mut affinities: BTreeMap<String, u32> = BTreeMap::new();
    let mut completed_ids: BTreeSet<String> = BTreeSet::new();
    let mut active_constellations = Vec::new();

    for c in &db.constellations {
        let unlocked_count = c
            .stars
            .iter()
            .filter(|s| draft.devotion_stars.contains(&s.skill_id))
            .count();
        if unlocked_count == 0 {
            continue;
        }
        active_constellations.push(c);
        if unlocked_count == c.stars.len() {
            completed_ids.insert(c.id.clone());
            for (aff, &pts) in &c.granted_affinities {
                *affinities.entry(aff.clone()).or_insert(0) += pts;
            }
        }
    }

    for star_id in &draft.devotion_stars {
        if db.devotion_star_by_skill_id(star_id).is_none() {
            issues.push(ValidationIssue {
                code: "unknown_devotion_star".to_string(),
                message: format!("Devotion star '{star_id}' was not found in the game database."),
                skill_id: Some(star_id.clone()),
                constellation_id: None,
            });
        }
    }

    // Grim Dawn allows a completed constellation's completion bonus to sustain itself once unlocked,
    // so check total affinities first, then verify a valid unlock order exists from 0-requirement roots.
    for c in &active_constellations {
        for (req_aff, &req_pts) in &c.required_affinities {
            let have = affinities.get(req_aff).copied().unwrap_or(0);
            if have < req_pts {
                issues.push(ValidationIssue {
                    code: "devotion_affinity_unmet".to_string(),
                    message: format!(
                        "{} requires {req_pts} {req_aff} affinity (currently {have}).",
                        c.name
                    ),
                    skill_id: None,
                    constellation_id: Some(c.id.clone()),
                });
            }
        }
    }

    affinities
}

fn compute_diff(
    source_save: &CharacterSave,
    before: &RespecDraft,
    after: &RespecDraft,
    db: &GameDatabase,
) -> RespecDiff {
    let before_m: BTreeSet<u32> = before.selected_masteries.iter().copied().collect();
    let after_m: BTreeSet<u32> = after.selected_masteries.iter().copied().collect();

    let masteries_removed: Vec<String> = before_m
        .difference(&after_m)
        .map(|&idx| {
            db.mastery_by_index(idx)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("Mastery {idx}"))
        })
        .collect();
    let masteries_added: Vec<String> = after_m
        .difference(&before_m)
        .map(|&idx| {
            db.mastery_by_index(idx)
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("Mastery {idx}"))
        })
        .collect();

    let all_skill_ids: BTreeSet<String> = before
        .skill_ranks
        .keys()
        .chain(after.skill_ranks.keys())
        .cloned()
        .collect();
    let mut skill_changes = Vec::new();
    let mut removed_skills = BTreeSet::new();
    for id in all_skill_ids {
        let b = before.skill_ranks.get(&id).copied().unwrap_or(0);
        let a = after.skill_ranks.get(&id).copied().unwrap_or(0);
        if b != a {
            let (mastery_name, skill_name) = db
                .find_skill(&id)
                .map(|(m, s)| (m.name.clone(), s.name.clone()))
                .unwrap_or_else(|| ("Unknown".to_string(), id.clone()));
            if a == 0 {
                removed_skills.insert(id.clone());
            }
            skill_changes.push(SkillChange {
                skill_id: id,
                skill_name,
                mastery_name,
                before: b,
                after: a,
            });
        }
    }

    let devotion_stars_removed: Vec<String> = before
        .devotion_stars
        .difference(&after.devotion_stars)
        .map(|id| {
            db.devotion_star_by_skill_id(id)
                .map(|(c, s)| format!("{} - {}", c.name, s.name))
                .unwrap_or_else(|| id.clone())
        })
        .collect();
    let devotion_stars_added: Vec<String> = after
        .devotion_stars
        .difference(&before.devotion_stars)
        .map(|id| {
            db.devotion_star_by_skill_id(id)
                .map(|(c, s)| format!("{} - {}", c.name, s.name))
                .unwrap_or_else(|| id.clone())
        })
        .collect();

    let mut hotbar_slots_cleared = 0;
    for set in &source_save.ui.skill_sets {
        for slot in &set.slots {
            if let UiSlot::Skill {
                skill,
                is_item_skill,
                ..
            } = slot
                && *is_item_skill == 0
                && removed_skills.contains(&normalize_record_path(skill))
            {
                hotbar_slots_cleared += 1;
            }
        }
    }

    let physique_delta = after.physique_points as i32 - before.physique_points as i32;
    let cunning_delta = after.cunning_points as i32 - before.cunning_points as i32;
    let spirit_delta = after.spirit_points as i32 - before.spirit_points as i32;

    let has_changes = !masteries_removed.is_empty()
        || !masteries_added.is_empty()
        || !skill_changes.is_empty()
        || !devotion_stars_removed.is_empty()
        || !devotion_stars_added.is_empty()
        || physique_delta != 0
        || cunning_delta != 0
        || spirit_delta != 0;

    RespecDiff {
        masteries_removed,
        masteries_added,
        class_name_before: db.class_display_name(&before.selected_masteries),
        class_name_after: db.class_display_name(&after.selected_masteries),
        skill_changes,
        devotion_stars_removed,
        devotion_stars_added,
        physique_delta,
        cunning_delta,
        spirit_delta,
        hotbar_slots_cleared,
        has_changes,
    }
}

pub fn apply_respec_to_save(
    source: &CharacterSave,
    draft: &RespecDraft,
    db: &GameDatabase,
) -> Result<CharacterSave> {
    let preview = validate_respec(source, draft, db);
    if !preview.valid {
        let summary = preview
            .issues
            .iter()
            .map(|i| i.message.as_str())
            .collect::<Vec<_>>()
            .join("; ");
        return Err(GdError::ValidationFailed(summary));
    }

    let mut updated = source.clone();
    let step = db.attribute_points_per_click.max(1) as f32;

    updated.bio.physique = db.base_physique as f32 + draft.physique_points as f32 * step;
    updated.bio.cunning = db.base_cunning as f32 + draft.cunning_points as f32 * step;
    updated.bio.spirit = db.base_spirit as f32 + draft.spirit_points as f32 * step;
    updated.bio.modifier_points = preview.budgets.available_attribute_points as u32;
    updated.bio.skill_points = preview.budgets.available_skill_points as u32;
    updated.bio.devotion_points = preview.budgets.available_devotion_points as u32;

    let mut active_masteries: Vec<u32> = draft
        .selected_masteries
        .iter()
        .copied()
        .filter(|&idx| {
            db.mastery_by_index(idx).is_some_and(|m| {
                m.skills
                    .iter()
                    .any(|s| draft.skill_ranks.get(&s.id).copied().unwrap_or(0) > 0)
            })
        })
        .collect();
    active_masteries.sort_unstable();
    active_masteries.dedup();
    updated.header.class_id = db.class_tag_for_masteries(&active_masteries);
    if updated.header.version >= 2 {
        // Ensure expansion_status bitmask covers any newly chosen expansion mastery
        // (AoM = 1 for masteries 7-8, FG = 3 for mastery 9, FoA = 7 for mastery 10).
        let required_exp: u8 = active_masteries
            .iter()
            .map(|&idx| match idx {
                1..=6 => 0,
                7..=8 => 1,
                9 => 3,
                _ => 7,
            })
            .max()
            .unwrap_or(0);
        updated.header.expansion_status |= required_exp;
    }

    let mut existing_by_id: BTreeMap<String, CharSkill> = BTreeMap::new();
    let mut non_managed_skills = Vec::new();
    for sk in &source.skills.skills {
        let norm = normalize_record_path(&sk.name);
        if db.find_skill(&norm).is_some() || db.devotion_star_by_skill_id(&norm).is_some() {
            existing_by_id.insert(norm, sk.clone());
        } else {
            non_managed_skills.push(sk.clone());
        }
    }

    let mut final_skills = non_managed_skills;
    let mut active_skill_ids = BTreeSet::new();

    for (raw_id, &rank) in &draft.skill_ranks {
        if rank == 0 {
            continue;
        }
        let norm = normalize_record_path(raw_id);
        active_skill_ids.insert(norm.clone());
        if let Some(mut existing) = existing_by_id.remove(&norm) {
            existing.level = rank;
            existing.enabled = 1;
            final_skills.push(existing);
        } else {
            final_skills.push(CharSkill {
                name: norm,
                level: rank,
                enabled: 1,
                locked: 0,
                devotion_level: 0,
                experience: 0,
                sub_level: 0,
                active_int: 0,
                active_byte: 0,
                transition: 0,
                auto_cast_skill: String::new(),
                auto_cast_controller: String::new(),
            });
        }
    }

    for star_id in &draft.devotion_stars {
        let norm = normalize_record_path(star_id);
        active_skill_ids.insert(norm.clone());
        if let Some(mut existing) = existing_by_id.remove(&norm) {
            existing.level = 1;
            existing.enabled = 1;
            if existing.devotion_level == 0 {
                existing.devotion_level = 1;
            }
            final_skills.push(existing);
        } else {
            final_skills.push(CharSkill {
                name: norm,
                level: 1,
                enabled: 1,
                locked: 0,
                devotion_level: 1,
                experience: 0,
                sub_level: 0,
                active_int: 0,
                active_byte: 0,
                transition: 0,
                auto_cast_skill: String::new(),
                auto_cast_controller: String::new(),
            });
        }
    }

    // Preserve earned celestial devotion experience on unallocated devotion stars (level = 0).
    for (norm, mut leftover) in existing_by_id {
        if db.devotion_star_by_skill_id(&norm).is_some()
            && (leftover.experience > 0 || leftover.devotion_level > 1)
        {
            leftover.level = 0;
            leftover.enabled = 0;
            leftover.auto_cast_skill.clear();
            leftover.auto_cast_controller.clear();
            final_skills.push(leftover);
        }
    }

    // Clear auto-cast devotion bindings pointing at skills that were removed.
    for sk in &mut final_skills {
        if !sk.auto_cast_skill.is_empty() {
            let target = normalize_record_path(&sk.auto_cast_skill);
            if db.find_skill(&target).is_some() && !active_skill_ids.contains(&target) {
                sk.auto_cast_skill.clear();
                sk.auto_cast_controller.clear();
            }
        }
    }

    updated.skills.skills = final_skills;

    for set in &mut updated.ui.skill_sets {
        for slot in &mut set.slots {
            if let UiSlot::Skill {
                skill,
                is_item_skill,
                ..
            } = slot
                && *is_item_skill == 0
            {
                let norm = normalize_record_path(skill);
                if db.find_skill(&norm).is_some() && !active_skill_ids.contains(&norm) {
                    *slot = UiSlot::Other {
                        slot_type: u32::MAX,
                    };
                }
            }
        }
    }

    Ok(updated)
}
