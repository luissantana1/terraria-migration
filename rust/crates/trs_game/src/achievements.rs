//! `Main.Achievements`: who listens to whom. A condition tells its achievement, an achievement the manager, the manager the chat and the popup.

use crate::game::Game;
use crate::state::{achievement, achievement_condition, achievement_initializer, achievement_manager};
use trs_worldgen::rt::{Map, Ref, Str};

/// `new AchievementManager()` and `AchievementInitializer.Load` (nothing on a server).
pub fn load(g: &Game) {
    let m = Ref::new(achievement_manager::Object::default());
    m.achievements.set(Map::new());
    m.achievement_icon_indexes.set(Map::new());
    g.achievements.set(m);
    achievement_initializer::load(g);
}

/// `AchievementCondition.OnComplete`: `Achievement.OnConditionComplete` of the achievement it belongs to.
pub fn on_complete(g: &Game, condition: &Ref<achievement_condition::Object>) {
    let owner = g.achievements.get().achievements.get().to_vec().into_iter().find(|(_, a)| a.conditions.get().to_vec().iter().any(|(_, c)| c.same(condition)));
    if let Some((_, a)) = owner {
        achievement::on_condition_complete(g, &a, condition.clone());
    }
}

/// `Achievement.OnCompleted`: `AchievementManager.AchievementCompleted`.
pub fn on_completed(g: &Game, a: &Ref<achievement::Object>) {
    achievement_manager::achievement_completed(g, &g.achievements.get(), a.clone());
}

/// `AchievementManager.OnAchievementCompleted`: the line in the chat with its sound; the popup reads the effect.
pub fn on_achievement_completed(g: &Game, a: &Ref<achievement::Object>) {
    achievement_initializer::on_achievement_completed(g, a.clone());
    crate::given::note_text(g, "achievement", &[], a.name.get());
}

/// `AchievementTagHandler.GenerateTag`.
pub fn tag(a: &Ref<achievement::Object>) -> Str {
    Str::new(&format!("[a:{}]", a.name.get().0.as_deref().unwrap_or("")))
}
