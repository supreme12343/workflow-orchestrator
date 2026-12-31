//! Workflow orchestrator: a DAG task executor with topological sort,
//! cycle detection, parallel levels and simulated execution with retries.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::env;
use std::fs;

#[derive(Debug, Clone, PartialEq)]
struct Task {
    name: String,
    deps: Vec<String>,
    retries: u32,
    fail_times: u32, // simulated failures before success
}

impl Task {
    fn new(name: &str, deps: &[&str]) -> Self {
        Task {
            name: name.to_string(),
            deps: deps.iter().map(|s| s.to_string()).collect(),
            retries: 0,
            fail_times: 0,
        }
    }
}

fn builtin_pipeline() -> Vec<Task> {
    let mut test = Task::new("test", &["build"]);
    test.retries = 2;
    test.fail_times = 1; // flaky test: passes on retry
    vec![
        Task::new("fetch", &[]),
        Task::new("lint", &["fetch"]),
        Task::new("build", &["fetch"]),
        Task::new("docs", &["fetch"]),
        test,
        Task::new("package", &["test", "lint"]),
        Task::new("deploy", &["package", "docs"]),
    ]
}

/// File format, one task per line (`#` starts a comment):
///   name: dep1, dep2 ; retries=2 ; fail=1
/// Dependencies and options are both optional.
fn parse_tasks(text: &str) -> Result<Vec<Task>, String> {
    let mut tasks = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split(';');
        let head = parts.next().unwrap_or("").trim();
        let (name, deps) = match head.split_once(':') {
            Some((name, deps)) => (
                name.trim().to_string(),
                deps.split(',')
                    .map(|d| d.trim().to_string())
                    .filter(|d| !d.is_empty())
                    .collect::<Vec<_>>(),
            ),
            None => (head.to_string(), Vec::new()),
        };
        if name.is_empty() {
            return Err(format!("line {}: missing task name", n + 1));
        }
        let mut task = Task { name, deps, retries: 0, fail_times: 0 };
        for opt in parts {
            let opt = opt.trim();
            if let Some(v) = opt.strip_prefix("retries=") {
                task.retries = v.trim().parse().map_err(|_| format!("line {}: bad retries", n + 1))?;
            } else if let Some(v) = opt.strip_prefix("fail=") {
                task.fail_times = v.trim().parse().map_err(|_| format!("line {}: bad fail", n + 1))?;
            } else if !opt.is_empty() {
                return Err(format!("line {}: unknown option '{opt}'", n + 1));
            }
        }
        tasks.push(task);
    }
    Ok(tasks)
}

fn validate(tasks: &[Task]) -> Result<(), String> {
    let names: BTreeSet<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
    if names.len() != tasks.len() {
        return Err("duplicate task name".to_string());
    }
    for t in tasks {
        for d in &t.deps {
            if !names.contains(d.as_str()) {
                return Err(format!("task '{}' depends on unknown task '{d}'", t.name));
            }
            if d == &t.name {
                return Err(format!("task '{}' depends on itself", t.name));
            }
        }
    }
    Ok(())
}

/// Kahn's algorithm; deterministic because ready tasks are taken in name order.
fn topo_sort(tasks: &[Task]) -> Result<Vec<String>, String> {
    validate(tasks)?;
    let mut indegree: BTreeMap<&str, usize> =
        tasks.iter().map(|t| (t.name.as_str(), t.deps.len())).collect();
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::new();
    for t in tasks {
        for d in &t.deps {
            dependents.entry(d.as_str()).or_default().push(t.name.as_str());
        }
    }
    let mut ready: BTreeSet<&str> = indegree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&name, _)| name)
        .collect();
    let mut order = Vec::new();
    while let Some(&name) = ready.iter().next() {
        ready.remove(name);
        order.push(name.to_string());
        if let Some(children) = dependents.get(name) {
            for &child in children {
                let deg = indegree.get_mut(child).unwrap();
                *deg -= 1;
                if *deg == 0 {
                    ready.insert(child);
                }
            }
        }
    }
    if order.len() != tasks.len() {
        let stuck: Vec<&str> = indegree
            .iter()
            .filter(|(_, &deg)| deg > 0)
            .map(|(&name, _)| name)
            .collect();
        return Err(format!("cycle detected involving: {}", stuck.join(", ")));
    }
    Ok(order)
}

/// Parallel levels: level(task) = 1 + max(level(dep)); tasks in one level
/// have no dependency between them and could run concurrently.
fn levels(tasks: &[Task], order: &[String]) -> Vec<Vec<String>> {
    let by_name: HashMap<&str, &Task> = tasks.iter().map(|t| (t.name.as_str(), t)).collect();
    let mut level_of: HashMap<&str, usize> = HashMap::new();
    for name in order {
        let lvl = by_name[name.as_str()]
            .deps
            .iter()
            .map(|d| level_of[d.as_str()] + 1)
            .max()
            .unwrap_or(0);
        level_of.insert(name.as_str(), lvl);
    }
    let depth = level_of.values().max().map(|m| m + 1).unwrap_or(0);
    let mut out = vec![Vec::new(); depth];
    for name in order {
        out[level_of[name.as_str()]].push(name.clone());
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
enum Status {
    Success { attempts: u32 },
    Failed { attempts: u32 },
    Skipped,
}

/// Simulated execution, level by level. A task fails `fail_times` times;
/// retries beyond that make it succeed. Dependents of failures are skipped.
fn execute(tasks: &[Task], lvls: &[Vec<String>]) -> BTreeMap<String, Status> {
    let by_name: HashMap<&str, &Task> = tasks.iter().map(|t| (t.name.as_str(), t)).collect();
    let mut status: BTreeMap<String, Status> = BTreeMap::new();
    for level in lvls {
        for name in level {
            let task = by_name[name.as_str()];
            let blocked = task
                .deps
                .iter()
                .any(|d| !matches!(status.get(d), Some(Status::Success { .. })));
            let s = if blocked {
                Status::Skipped
            } else if task.fail_times <= task.retries {
                Status::Success { attempts: task.fail_times + 1 }
            } else {
                Status::Failed { attempts: task.retries + 1 }
            };
            status.insert(name.clone(), s);
        }
    }
    status
}

fn run(tasks: &[Task]) -> Result<(), String> {
    let order = topo_sort(tasks)?;
    let lvls = levels(tasks, &order);
    println!("Topological order: {}", order.join(" -> "));
    println!("\nParallel levels ({}):", lvls.len());
    for (i, level) in lvls.iter().enumerate() {
        println!("  level {i}: [{}]", level.join(", "));
    }
    println!("\nExecuting (simulated)...");
    let status = execute(tasks, &lvls);
    for (i, level) in lvls.iter().enumerate() {
        for name in level {
            match &status[name] {
                Status::Success { attempts } => {
                    println!("  [level {i}] {name}: OK after {attempts} attempt(s)")
                }
                Status::Failed { attempts } => {
                    println!("  [level {i}] {name}: FAILED after {attempts} attempt(s)")
                }
                Status::Skipped => println!("  [level {i}] {name}: SKIPPED (dependency failed)"),
            }
        }
    }
    let ok = status.values().filter(|s| matches!(s, Status::Success { .. })).count();
    println!("\nResult: {ok}/{} tasks succeeded", tasks.len());
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let tasks = if let Some(path) = args.first() {
        match fs::read_to_string(path) {
            Ok(text) => match parse_tasks(&text) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("parse error: {e}");
                    std::process::exit(1);
                }
            },
            Err(e) => {
                eprintln!("cannot read {path}: {e}");
                std::process::exit(1);
            }
        }
    } else {
        println!("=== Workflow Orchestrator (built-in pipeline) ===");
        builtin_pipeline()
    };
    if let Err(e) = run(&tasks) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topo_order_respects_dependencies() {
        let tasks = builtin_pipeline();
        let order = topo_sort(&tasks).unwrap();
        let pos = |n: &str| order.iter().position(|x| x == n).unwrap();
        assert!(pos("fetch") < pos("build"));
        assert!(pos("build") < pos("test"));
        assert!(pos("test") < pos("package"));
        assert!(pos("package") < pos("deploy"));
    }

    #[test]
    fn cycle_is_detected() {
        let tasks = parse_tasks("a: b\nb: c\nc: a\n").unwrap();
        let err = topo_sort(&tasks).unwrap_err();
        assert!(err.contains("cycle"), "{err}");
    }

    #[test]
    fn levels_group_independent_tasks() {
        let tasks = builtin_pipeline();
        let order = topo_sort(&tasks).unwrap();
        let lvls = levels(&tasks, &order);
        assert_eq!(lvls[0], vec!["fetch"]);
        assert!(lvls[1].contains(&"build".to_string()));
        assert!(lvls[1].contains(&"lint".to_string()));
    }

    #[test]
    fn retries_recover_and_failures_skip_dependents() {
        let tasks = parse_tasks("a ; retries=2 ; fail=1\nb: a\nc ; retries=0 ; fail=3\nd: c\n").unwrap();
        let order = topo_sort(&tasks).unwrap();
        let status = execute(&tasks, &levels(&tasks, &order));
        assert_eq!(status["a"], Status::Success { attempts: 2 });
        assert!(matches!(status["b"], Status::Success { .. }));
        assert!(matches!(status["c"], Status::Failed { .. }));
        assert_eq!(status["d"], Status::Skipped);
    }

    #[test]
    fn unknown_dependency_is_an_error() {
        let tasks = parse_tasks("a: ghost\n").unwrap();
        assert!(topo_sort(&tasks).unwrap_err().contains("unknown"));
    }
}
