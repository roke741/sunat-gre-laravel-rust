mod inspire;
mod preview_despatch_advice;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    // A worker crash can strand a run without its wake-up job.
    schedule.command("workflow:recover").every_five_minutes();
    schedule.command("workflow:prune").daily();
}
