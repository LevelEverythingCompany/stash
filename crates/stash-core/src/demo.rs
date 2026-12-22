use chrono::{Duration, Utc};

use crate::error::Result;
use crate::models::TrustLabel;
use crate::storage::Notebook;

/// Populates a 100% fictional demo notebook so beginners can explore every feature
/// (Green memories, Yellow aged/inferred memories, a Replaced memory, handoff notes,
/// and a mistake warning) before connecting any AI.
pub fn seed_demo_notebook(notebook: &Notebook) -> Result<()> {
    let now = Utc::now();

    // Fresh Green memories ("I know this") — fictional persona Maya & her hobbies
    notebook.remember_with_label(
        "Maya is planting heirloom cherry tomatoes, sweet basil, and sugar snap peas in two raised cedar beds this spring.",
        "You told me directly",
        TrustLabel::Green,
        None,
        now - Duration::hours(2),
    )?;

    notebook.remember_with_label(
        "Maya's neighborhood book club meets on the first Thursday of every month at 7:00 PM at Maple Street Library.",
        "You told me directly",
        TrustLabel::Green,
        None,
        now - Duration::days(3),
    )?;

    notebook.remember_with_label(
        "Maya prefers warm, plain-English writing without corporate buzzwords or long bullet walls.",
        "You told me directly",
        TrustLabel::Green,
        None,
        now - Duration::days(5),
    )?;

    notebook.remember_with_label(
        "Maya's sourdough starter is named Bubbles and lives in the fridge; she feeds it every Friday evening for Saturday baking.",
        "Weekend baking chat",
        TrustLabel::Green,
        None,
        now - Duration::days(8),
    )?;

    notebook.remember_with_label(
        "For the community garden newsletter, keep each issue under 400 words with one seasonal recipe at the end.",
        "Newsletter kickoff",
        TrustLabel::Green,
        None,
        now - Duration::days(1),
    )?;

    // Replaced memory example: old budget replaced by updated budget
    let old_budget = notebook.remember_with_label(
        "Spring garden seed and soil budget is $75 total.",
        "Early winter brainstorm",
        TrustLabel::Green,
        None,
        now - Duration::days(40),
    )?;

    notebook.correct_at(
        &old_budget.id,
        "Spring garden seed and soil budget is $120 total so there is room for compost and a drip hose.",
        Some("You updated this directly"),
        now - Duration::hours(1),
    )?;

    // Yellow memories ("I think this") — one aged past 90 days, one from an older chat
    notebook.remember_with_label(
        "Maya was thinking about borrowing a cold frame from her neighbor Sam to start lettuce early.",
        "Autumn chat (needs a quick check)",
        TrustLabel::Yellow,
        None,
        now - Duration::days(24),
    )?;

    notebook.remember_with_label(
        "Maya uses an old ceramic watering can on the back porch for seedlings.",
        "Last season's garden notes",
        TrustLabel::Green,
        None,
        now - Duration::days(112), // Automatically ages to Yellow (> 90 days)
    )?;

    // Starter Crew handoff notes (fictional project)
    notebook.add_handoff_note_at(
        "Planner",
        "Researcher",
        "Spring Garden Newsletter",
        "Mapped out three short sections: raised-bed checklist, frost-date reminder, and a quick pea-shoot salad recipe.",
        "Look up safe last-frost tips for raised cedar beds and double-check basil spacing.",
        now - Duration::hours(3),
    )?;

    notebook.add_handoff_note_at(
        "Researcher",
        "Writer",
        "Spring Garden Newsletter",
        "Gathered frost-date notes and confirmed sweet basil grows well right beside cherry tomatoes with 12 inches of space.",
        "Draft a warm 350-word newsletter using Maya's plain-English style and add the salad recipe at the end.",
        now - Duration::hours(1),
    )?;

    // Mistakes log entry so the librarian can warn before it repeats
    notebook.log_mistake_at(
        "Spring Garden Newsletter",
        "Writer",
        "Used formal marketing phrases like 'synergize your harvest' in an earlier draft.",
        "Keep the tone warm, neighborly, and plain-English — never use corporate buzzwords.",
        now - Duration::days(2),
    )?;

    // Seed a realistic initial search savings example for today
    notebook.record_search_savings_at(48, 360, now - Duration::minutes(30))?;

    Ok(())
}
