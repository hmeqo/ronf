use anyhow::Result;
use console::style;
use dialoguer::Confirm;
use ronf_core::{RonfSvc, report::Outcome};

use crate::cli::{CommandOutput, args::SyncArgs, render};

pub fn run(args: SyncArgs, ronf: &mut RonfSvc) -> Result<CommandOutput> {
    let intent = ronf.current_intent();
    let plan = ronf.drift_plan(&intent)?;
    let docs = ronf.docs_preview(&plan);
    let view = ronf.plan_view(&plan);

    if view.groups.is_empty() && docs.is_empty() {
        let out = vec![format!(
            "{}  Everything is already in sync",
            style("✓").green()
        )];
        if args.plan {
            return Ok(CommandOutput::new(out, 0));
        }
        // entries 为空的空壳节点由 apply prune 并落盘；无残留时脏检查判 state 未变，不写盘。
        let report = ronf.apply_intent(&intent)?;
        return Ok(CommandOutput::new(out, exit_of(&report.actions)));
    }

    let plan_lines = render::render_plan(&view);
    if args.plan {
        let mut out = plan_lines;
        out.push(render::paint(
            "(plan only — nothing applied)",
            render::Tone::Dim,
        ));
        return Ok(CommandOutput::new(out, 0));
    }
    // The preview must be visible before the interactive confirmation.
    println!("{}", plan_lines.join("\n"));
    let proceed = if args.yes {
        true
    } else {
        match Confirm::new()
            .with_prompt("Proceed?")
            .default(true)
            .interact_opt()
        {
            Ok(Some(b)) => b,
            Ok(None) => {
                println!("cancelled");
                return Ok(CommandOutput::new(Vec::new(), 0));
            }
            Err(_) => {
                println!("cancelled (no confirmation available)");
                return Ok(CommandOutput::new(Vec::new(), 0));
            }
        }
    };
    if !proceed {
        println!("cancelled");
        return Ok(CommandOutput::new(Vec::new(), 0));
    }

    let report = ronf.apply_intent(&intent)?;
    let exit = exit_of(&report.actions);
    let view = ronf.report_view(&report);
    Ok(CommandOutput::new(render::render_report(&view), exit))
}

fn exit_of(actions: &[ronf_core::report::ActionResult]) -> u8 {
    if actions
        .iter()
        .any(|a| matches!(a.outcome, Outcome::Failed(_)))
    {
        1
    } else {
        0
    }
}
