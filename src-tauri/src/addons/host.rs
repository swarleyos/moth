//! The addon's side: a separate process that runs one addon's script.
//!
//! The script gets the JavaScript language and the `moth` object from `api.js`.
//! The engine has no files, network, programs or timers to offer, and this process
//! has no connection to Tauri. The only way out is a message to MOTH.

use std::{
    cell::{Cell, RefCell},
    io::{self, BufReader, Read, Write},
    rc::Rc,
    time::{Duration, Instant},
};

use rquickjs::{CatchResultExt, Context, Ctx, Function, Module, Object, Runtime};
use serde_json::json;

use super::protocol::{FromAddon, ToAddon, receive, send};

const API: &str = include_str!("api.js");
const MEMORY_BYTES: usize = 64 * 1024 * 1024;
const STACK_BYTES: usize = 256 * 1024;
/// For one command, action or redraw.
const TIME_LIMIT: Duration = Duration::from_secs(5);

struct Pipe {
    input: BufReader<Box<dyn Read>>,
    output: Box<dyn Write>,
}

impl Pipe {
    fn request(&mut self, kind: &str, text: String) -> io::Result<String> {
        if kind == "log" {
            let text = text.chars().take(2000).collect();
            send(&mut self.output, &FromAddon::Log { text })?;
            return Ok(String::new());
        }
        let request = serde_json::from_str(&text)?;
        send(&mut self.output, &FromAddon::Call { request })?;
        match receive(&mut self.input)? {
            Some(reply @ ToAddon::Reply { .. }) => Ok(serde_json::to_string(&reply)?),
            _ => Err(io::Error::other("MOTH did not answer")),
        }
    }
}

/// Runs an addon until MOTH closes the connection or the addon fails.
pub fn run(
    input: impl Read + 'static,
    output: impl Write + 'static,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pipe = Pipe {
        input: BufReader::new(Box::new(input)),
        output: Box::new(output),
    };
    let Some(start) = receive::<ToAddon>(&mut pipe.input)? else {
        return Ok(());
    };
    let pipe = Rc::new(RefCell::new(pipe));
    let clock = Clock::default();

    let runtime = Runtime::new()?;
    runtime.set_memory_limit(MEMORY_BYTES);
    runtime.set_max_stack_size(STACK_BYTES);
    let watch = clock.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || watch.is_over())));

    let result = Context::full(&runtime)?.with(|ctx| serve(&ctx, &pipe, &clock, &start));
    if let Err(error) = result {
        let reason = if clock.is_over() {
            format!("it took longer than {} seconds", TIME_LIMIT.as_secs())
        } else {
            error
        };
        send(&mut pipe.borrow_mut().output, &FromAddon::Failed { reason })?;
    }
    Ok(())
}

fn serve(
    ctx: &Ctx,
    pipe: &Rc<RefCell<Pipe>>,
    clock: &Clock,
    start: &ToAddon,
) -> Result<(), String> {
    let ToAddon::Start { code, .. } = start else {
        return Err("MOTH did not start it properly".into());
    };
    let connection = pipe.clone();
    let watch = clock.clone();
    let native = move |kind: String, text: String| {
        let asked = Instant::now();
        let answer = connection
            .borrow_mut()
            .request(&kind, text)
            .unwrap_or_else(|error| json!({ "error": error.to_string() }).to_string());
        // Waiting for MOTH does not count.
        watch.extend(asked.elapsed());
        answer
    };
    let start_text = serde_json::to_string(start).map_err(|e| e.to_string())?;

    clock.restart();
    let load = || -> rquickjs::Result<(Function, Function)> {
        let api: Function = ctx.eval(API)?;
        let hooks: Object = api.call((Function::new(ctx.clone(), native)?, start_text))?;
        Module::evaluate(ctx.clone(), "main.js", code.as_str())?.finish::<()>()?;
        Ok((hooks.get("handle")?, hooks.get("finish")?))
    };
    let (handle, finish) = load().catch(ctx).map_err(|e| e.to_string())?;

    loop {
        run_jobs(ctx, clock)?;
        let done: String = finish.call(()).catch(ctx).map_err(|e| e.to_string())?;
        if clock.is_over() {
            return Err("out of time".into());
        }
        let mut pipe = pipe.borrow_mut();
        writeln!(pipe.output, "{done}")
            .and_then(|()| pipe.output.flush())
            .map_err(|e| e.to_string())?;
        let next: Option<ToAddon> = receive(&mut pipe.input).map_err(|e| e.to_string())?;
        drop(pipe);
        let Some(message) = next else {
            return Ok(());
        };
        clock.restart();
        let text = serde_json::to_string(&message).map_err(|e| e.to_string())?;
        handle
            .call::<_, ()>((text,))
            .catch(ctx)
            .map_err(|e| e.to_string())?;
    }
}

/// Runs what promises have queued. They can queue more, without end.
fn run_jobs(ctx: &Ctx, clock: &Clock) -> Result<(), String> {
    // The engine runs jobs while waiting for a promise. This one never settles, so
    // it reports that it would block once there is nothing left to run.
    let (never, _resolve, _reject) = ctx.promise().map_err(|e| e.to_string())?;
    let result = never.finish::<()>();
    if clock.is_over() {
        return Err("out of time".into());
    }
    match result {
        Ok(()) | Err(rquickjs::Error::WouldBlock) => Ok(()),
        // Ordinary errors go to the script's own promise instead.
        Err(_) => Err("an async task could not finish".into()),
    }
}

/// Stays over once it has run out, so a script cannot catch the error and go on.
#[derive(Clone, Default)]
struct Clock(Rc<Cell<Option<Instant>>>);

impl Clock {
    fn restart(&self) {
        self.0.set(Some(Instant::now() + TIME_LIMIT));
    }

    fn extend(&self, by: Duration) {
        self.0.set(self.0.get().map(|end| end + by));
    }

    fn is_over(&self) -> bool {
        self.0.get().is_some_and(|end| Instant::now() > end)
    }
}
