//! Guided measurement of driver fields found by reversing `EAPO.dll`: peak
//! meters, voice activity, suggested gain, the noise gate's threshold and the
//! driver's own noise reduction.
//!
//! Shows prompts in the console (speak, be quiet, type), switches the fields for
//! each step while recording from the EPOS microphone, and logs levels only, never
//! sound. The original fields are saved to a file first and written back at the end;
//! `driverlab restore` does the same after an interruption.

use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eposctl::audio::Endpoint;
use eposctl::win::wide;
use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Memory::{FILE_MAP_READ, FILE_MAP_WRITE, MapViewOfFile, OpenFileMappingW};
use windows_sys::Win32::System::Threading::{OpenEventW, OpenMutexW, ReleaseMutex, SetEvent, WaitForSingleObject};

type Error = Box<dyn std::error::Error>;

/// Mapped size; the driver's section is one page.
const LEN: usize = 0x488;
const OUT: usize = 0x440;
/// The words this tool may change: flags, gate level, NR preset, monitor flags.
const WORDS: [usize; 6] = [0x40, 0x44, 0x98, 0xA0, 0xB0, 0xB8];

struct Block {
    view: *mut u8,
    mutex: *mut core::ffi::c_void,
    event: *mut core::ffi::c_void,
}

impl Block {
    fn open() -> Result<Self, Error> {
        let (_, base) = eposctl::apo::discover()?.into_iter().next().ok_or("没有找到 EPOS 驱动")?;
        let name = |s: &str| wide(&format!("Global\\{base}_{s}"));
        // SAFETY: plain calls with valid names; results are checked.
        unsafe {
            let access = FILE_MAP_READ | FILE_MAP_WRITE;
            let map = OpenFileMappingW(access, 0, name("memory").as_ptr());
            let view = MapViewOfFile(map, access, 0, 0, LEN).Value.cast::<u8>();
            let mutex = OpenMutexW(0x0010_0001, 0, name("mutex").as_ptr());
            let event = OpenEventW(0x0010_0002, 0, name("event").as_ptr());
            if view.is_null() || mutex.is_null() || event.is_null() {
                return Err(io::Error::last_os_error().into());
            }
            Ok(Self { view, mutex, event })
        }
    }

    fn word(&self, off: usize) -> u32 {
        assert!(off.is_multiple_of(4) && off + 4 <= LEN);
        // SAFETY: aligned and inside the view.
        unsafe { self.view.add(off).cast::<u32>().read_volatile() }
    }

    /// Change the settings words under the driver's mutex and tell the driver.
    fn write(&self, f: impl FnOnce(&mut Words)) -> Result<(), Error> {
        // SAFETY: valid handles; writes are aligned, inside the view and below the
        // area the driver owns.
        unsafe {
            if !matches!(WaitForSingleObject(self.mutex, 2000), WAIT_OBJECT_0 | WAIT_ABANDONED) {
                return Err("timed out waiting for the driver".into());
            }
            let before = self.words();
            let mut next = before;
            f(&mut next);
            for (i, off) in WORDS.into_iter().enumerate() {
                if next[i] != before[i] {
                    self.view.add(off).cast::<u32>().write_volatile(next[i]);
                }
            }
            ReleaseMutex(self.mutex);
            SetEvent(self.event);
        }
        Ok(())
    }

    fn words(&self) -> Words {
        WORDS.map(|off| self.word(off))
    }
}

type Words = [u32; WORDS.len()];

fn set_byte(w: &mut Words, off: usize, v: u8) {
    let i = WORDS.iter().position(|&o| o == off & !3).expect("a word in WORDS");
    let mut b = w[i].to_le_bytes();
    b[off & 3] = v;
    w[i] = u32::from_le_bytes(b);
}

fn state_file() -> PathBuf {
    std::env::temp_dir().join("eposctl-driverlab-original.txt")
}

fn restore(b: &Block) -> Result<(), Error> {
    let text = std::fs::read_to_string(state_file())?;
    let saved: Vec<u32> = text.split_whitespace().map(|w| u32::from_str_radix(w, 16)).collect::<Result<_, _>>()?;
    let saved: Words = saved.try_into().map_err(|_| "bad state file")?;
    b.write(|w| *w = saved)?;
    if b.words() != saved {
        return Err("the settings did not read back as restored".into());
    }
    std::fs::remove_file(state_file())?;
    Ok(())
}

#[derive(Clone, Copy)]
struct Step {
    id: &'static str,
    prompt: &'static str,
    secs: f32,
    /// Gate amount, `None` = off.
    gate: Option<f32>,
    /// Driver noise reduction preset, 0 = off.
    nr: u32,
}

const QUIET: &str = "安静，不要说话";
const SPEAK: &str = "用平时的音量说话，随便说，中间停顿几次";

/// Short on purpose: about half a minute with the pauses.
fn steps() -> Vec<Step> {
    let step = |id, prompt, secs| Step { id, prompt, secs, gate: None, nr: 0 };
    vec![
        step("quiet", QUIET, 4.0),
        step("speak", SPEAK, 7.0),
        Step { gate: Some(0.4), ..step("gate40", "再说一遍，从小声慢慢说到大声", 7.0) },
        Step { nr: 1, ..step("nr1-quiet", QUIET, 4.0) },
    ]
}

fn apply(b: &Block, s: &Step) -> Result<(), Error> {
    b.write(|w| {
        set_byte(w, 0x42, 0); // no mic EQ, so levels compare
        set_byte(w, 0x43, u8::from(s.nr > 0));
        set_byte(w, 0x44, u8::from(s.gate.is_some()));
        set_byte(w, 0x46, 1);
        for flag in [0xB0, 0xB8, 0xBA] {
            set_byte(w, flag, 1);
        }
        w[2] = s.gate.unwrap_or(0.0).to_bits();
        w[3] = s.nr;
    })
}

/// One 20 ms block: the recorded level and what the driver reported.
struct Row {
    step: usize,
    t: f32,
    rms: f32,
    peak: f32,
    out: [f32; (LEN - OUT) / 4],
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}

const LEAD_IN: Duration = Duration::from_millis(1800);

/// Run the steps, saving after each one so that a partial run still counts.
fn measure(b: &Block, mic: &Endpoint, steps: &[Step]) -> Result<(), Error> {
    let mut rows = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        apply(b, s)?;
        println!("\n[{}/{}]  {}  （{:.0} 秒）", i + 1, steps.len(), s.prompt, s.secs);
        let start = Instant::now() + LEAD_IN;
        let end = start + Duration::from_secs_f32(s.secs);
        let mut buf: Vec<f32> = Vec::new();
        eposctl::audio::capture(
            &mic.id,
            || Instant::now() < end,
            |x, rate| {
                let now = Instant::now();
                if now < start {
                    return;
                }
                buf.extend_from_slice(x);
                let n = (rate / 50) as usize;
                while buf.len() >= n {
                    let block: Vec<f32> = buf.drain(..n).collect();
                    rows.push(Row {
                        step: i,
                        t: (now - start).as_secs_f32(),
                        rms: db((block.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt()),
                        peak: db(block.iter().fold(0.0, |m: f32, v| m.max(v.abs()))),
                        out: std::array::from_fn(|k| f32::from_bits(b.word(OUT + k * 4))),
                    });
                }
            },
        )?;
        save(&mic.name, &steps[..=i], &rows)?;
    }
    Ok(())
}

fn quantiles(mut v: Vec<f32>) -> String {
    v.sort_by(f32::total_cmp);
    let q = |p: f32| v.get(((v.len().max(1) - 1) as f32 * p).round() as usize).copied().unwrap_or(f32::NAN);
    format!("{:8.2} {:8.2} {:8.2} {:8.2} {:8.2}", q(0.0), q(0.1), q(0.5), q(0.9), q(1.0))
}

fn summary(steps: &[Step], rows: &[Row]) -> String {
    let mut s = String::from("step        value        min      p10      p50      p90      max\n");
    for (i, step) in steps.iter().enumerate() {
        let of = |f: &dyn Fn(&Row) -> f32| quantiles(rows.iter().filter(|r| r.step == i).map(f).collect());
        let _ = writeln!(s, "{:<11} rms      {}", step.id, of(&|r| r.rms));
        let _ = writeln!(s, "{:<11} peak     {}", step.id, of(&|r| r.peak));
        for k in (0x464 - OUT) / 4..(LEN - OUT) / 4 {
            let _ = writeln!(s, "{:<11} 0x{:03X}    {}", step.id, OUT + k * 4, of(&|r| r.out[k]));
        }
    }
    s
}

fn csv(steps: &[Step], rows: &[Row]) -> String {
    let mut s = String::from("step,t,rms,peak");
    (OUT..LEN).step_by(4).for_each(|o| write!(s, ",x{o:03X}").unwrap_or_default());
    for r in rows {
        let _ = write!(s, "\n{},{:.2},{:.1},{:.1}", steps[r.step].id, r.t, r.rms, r.peak);
        r.out.iter().for_each(|v| write!(s, ",{v:.3}").unwrap_or_default());
    }
    s
}

unsafe extern "system" {
    fn SetConsoleCtrlHandler(handler: unsafe extern "system" fn(u32) -> i32, add: i32) -> i32;
}

/// Closing the window or Ctrl+C: put the settings back before the process ends.
unsafe extern "system" fn on_close(_event: u32) -> i32 {
    if state_file().exists() {
        let _ = Block::open().and_then(|b| restore(&b));
    }
    std::process::exit(1);
}

fn save(mic: &str, steps: &[Step], rows: &[Row]) -> io::Result<()> {
    let dir = std::env::temp_dir();
    let text = format!("mic {mic}\nblocks {}\n{}", rows.len(), summary(steps, rows));
    std::fs::write(dir.join("eposctl-driverlab.txt"), text)?;
    std::fs::write(dir.join("eposctl-driverlab.csv"), csv(steps, rows))
}

fn run() -> Result<(), Error> {
    let b = Block::open()?;
    if std::env::args().nth(1).as_deref() == Some("restore") {
        restore(&b)?;
        println!("已恢复原来的设置");
        return Ok(());
    }
    if state_file().exists() {
        restore(&b)?; // left over from an interrupted run
    }
    let ep = eposctl::audio::epos_endpoint(eposctl::audio::Flow::Input)?.ok_or("没有找到 EPOS 麦克风")?;
    let before = b.words();
    std::fs::write(state_file(), before.map(|w| format!("{w:08x}")).join(" "))?;
    println!("eposctl 驱动测试。戴好耳机，把麦克风杆放下。");
    println!("只记录音量数值，不保存录音。约半分钟，共 4 步，结束后自动恢复设置。");
    println!("\n准备好后按回车开始……");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;

    let steps = steps();
    // SAFETY: the handler only uses its own handles.
    unsafe { SetConsoleCtrlHandler(on_close, 1) };
    let measured = measure(&b, &ep, &steps);
    let restored = restore(&b);
    measured?;
    restored?;
    println!("\n测完了，设置已恢复。可以关掉这个窗口。");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        println!("\n出错了：{e}");
        let _ = std::fs::write(std::env::temp_dir().join("eposctl-driverlab.txt"), format!("error {e}"));
    }
    let _ = io::stdin().read_line(&mut String::new());
}
