use super::{Case, bounded, focused_cases, remove_finished_image, workspace};
use std::{env, fs, process::Command, time::Duration};

#[test]
fn native_control_flow_and_profile_conformance() {
    let dir = workspace("control flow");
    let mut results = focused_cases(&dir.0, include_str!("../data/control-flow.tsv"));
    let mut seed = 0x5a1e_0010u32;
    let mut sample = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        i64::from((seed >> 16) % 12) + 1
    };
    for index in 0..64 {
        let a = sample();
        let b = sample();
        let (source, value) = match index % 4 {
            0 => {
                let s = format!(
                    "i=0 total=0 While i<{a} do If i%2==0 then Set total to total+{b} else Set total to total-1 End if Set i to i+1 End while"
                );
                (s, (a + 1) / 2 * b - a / 2)
            }
            1 => {
                // Euler's common-divisor characterization is independent of Euclid's loop.
                let gcd = (1..=a.min(b))
                    .rev()
                    .find(|d| a % d == 0 && b % d == 0)
                    .unwrap();
                (
                    format!(
                        "a={a} b={b} While b!=0 do old=b Set b to a%b Set a to old End while total=a"
                    ),
                    gcd,
                )
            }
            2 => {
                let s = format!(
                    "i={a} total=0 While i>0 do j=i While j>0 do Set total to total+{b} Set j to j-1 End while Set i to i-1 End while"
                );
                (s, a * (a + 1) / 2 * b)
            }
            _ => {
                let s = format!(
                    "i=0 total={a} flip=true While i<{b} do If flip then Set total to total+i else Set total to total-i End if Set flip to not flip Set i to i+1 End while"
                );
                let alternating = if b % 2 == 0 { -(b / 2) } else { b / 2 };
                (s, a + alternating)
            }
        };
        let input = format!("{source} Yield total + {index}");
        let expected = (value + index).to_string();
        results.check(
            &dir.0,
            Case {
                id: &format!("CD-{:03}", index + 1),
                edition: "evolution",
                input: input.as_bytes(),
                p32: &expected,
                p64: &expected,
                primary: "-",
                group: "-",
            },
        );
    }
    if let Some(path) = env::var_os("SYLE_CONTROL_RESULTS") {
        fs::write(path, results.rows).unwrap();
    }
}

#[test]
fn native_infinite_loop_is_accepted_and_test_process_is_reaped() {
    let dir = workspace("infinite loop");
    let src = dir.0.join("forever.syl");
    let exe = dir.0.join("forever.exe");
    fs::write(&src, "While true do End while Yield 0").unwrap();
    let built = bounded(
        Command::new(env!("CARGO_BIN_EXE_syle"))
            .args(["build", "--edition", "evolution"])
            .arg(src)
            .arg("-o")
            .arg(&exe),
        Duration::from_secs(30),
    )
    .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert!(bounded(&mut Command::new(&exe), Duration::from_millis(300)).is_none());
    remove_finished_image(&exe).unwrap();
}
