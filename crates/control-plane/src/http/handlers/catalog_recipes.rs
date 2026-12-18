use laravel::prelude::*;
use rpg_core::crafting::RecipeDef;
use rpg_core::registry::GameRegistry;
use serde::Serialize;

#[derive(Serialize)]
pub struct RecipeView {
    #[serde(flatten)]
    pub recipe: RecipeDef,
    pub output_name: String,
    pub ingredient_names: Vec<String>,
}

pub async fn index(registry: Inject<GameRegistry>) -> Json<Vec<RecipeView>> {
    let name_of = |id: &rpg_core::ids::ItemTemplateId| {
        registry
            .items
            .get(id)
            .map_or_else(|| id.to_string(), |item| item.display_name.clone())
    };

    let mut recipes: Vec<RecipeView> = registry
        .recipes
        .values()
        .map(|recipe| RecipeView {
            output_name: name_of(&recipe.output_item_id),
            ingredient_names: recipe
                .ingredients
                .iter()
                .map(|i| name_of(&i.item_template_id))
                .collect(),
            recipe: recipe.clone(),
        })
        .collect();
    recipes.sort_by(|a, b| {
        (a.recipe.required_profession_level, a.recipe.id.as_str())
            .cmp(&(b.recipe.required_profession_level, b.recipe.id.as_str()))
    });

    Json(recipes)
}
