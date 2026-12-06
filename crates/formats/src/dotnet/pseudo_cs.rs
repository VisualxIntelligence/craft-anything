//! IL -> pseudo-C#.
//!
//! A readable rendering of one method body built by folding IL onto an expression stack: a call
//! becomes `obj.Name(a, b)`, a field write becomes `obj.field = value`, a conditional branch
//! becomes `if (!cond) goto IL_xxxx;`. It reconstructs *expressions* and *branch labels*, not
//! blocks: braces, loops and exception regions are left to the reader (and to a real decompiler).
//!
//! Everything here is a rendering choice, never a measurement. Call arity, `this` and the return
//! type come from the metadata signature through [`Hooks`]; an opcode with no rule emits a `//`
//! comment and is recorded in [`Rendered::unhandled`], never guessed.

use super::cil::{Instr, Operand, OperandKind};
use serde::Serialize;
use std::collections::BTreeSet;

/// Deepest expression stack rendered; deeper pushes are dropped to `?`.
pub const MAX_STACK: usize = 256;

/// One rendered line, tied to the IL offset it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub il: u32,
    pub text: String,
}

/// What a call token needs: its display name, fixed argument count, whether it takes `this`, and
/// whether it leaves a value on the stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallShape {
    pub name: String,
    pub args: usize,
    pub has_this: bool,
    pub returns_value: bool,
}

/// How to name the things a token points at.
pub struct Hooks<'a> {
    /// A call target (`call`, `callvirt`, `newobj`, `ldftn`, `ldtoken`).
    pub call: &'a dyn Fn(u32) -> CallShape,
    /// A field token (`ldfld`, `stfld`, `ldsfld`, `stsfld`, `ldflda`).
    pub field: &'a dyn Fn(u32) -> String,
    /// A type token (`box`, `castclass`, `isinst`, `newarr`, `initobj`).
    pub ty: &'a dyn Fn(u32) -> String,
    /// A user-string token (`ldstr`), already quoted for display.
    pub string: &'a dyn Fn(u32) -> String,
}

/// A metadata name as C# would write it: `Ns.Type::Member(int)` becomes `Ns.Type.Member`.
/// Member names cannot contain parentheses, so a trailing parameter list is always the signature
/// the resolver appended and never part of the name.
fn display_name(raw: &str) -> String {
    let stripped = match raw.strip_suffix(')') {
        Some(rest) => match rest.rfind('(') {
            Some(i) => &rest[..i],
            None => raw,
        },
        None => raw,
    };
    stripped.replace("::", ".")
}

/// A rendered method body.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Rendered {
    pub lines: Vec<Line>,
    /// Opcodes with no rule, as `IL_xxxx: opcode`. Empty means every instruction was rendered.
    pub unhandled: Vec<String>,
    /// Values still on the expression stack at the end (an unbalanced body).
    pub stack_left: usize,
    /// False when `max_lines` cut the rendering short.
    pub complete: bool,
}

impl Rendered {
    /// The rendered text, one statement per line.
    pub fn text(&self) -> String {
        self.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
    }
}

fn arg_name(params: &[String], n: usize) -> String {
    params.get(n).cloned().unwrap_or_else(|| format!("arg{n}"))
}

fn local_name(locals: &[String], n: usize) -> String {
    locals.get(n).cloned().unwrap_or_else(|| format!("loc{n}"))
}

fn conv_type(opcode: &str) -> &'static str {
    match opcode.trim_start_matches("conv.") {
        "i1" => "sbyte",
        "u1" => "byte",
        "i2" => "short",
        "u2" => "ushort",
        "i4" => "int",
        "u4" => "uint",
        "i8" => "long",
        "u8" => "ulong",
        "i" => "nint",
        "u" => "nuint",
        "r4" => "float",
        _ => "double",
    }
}

fn binary_op(opcode: &str) -> Option<&'static str> {
    Some(match opcode {
        "add" | "add.ovf" | "add.ovf.un" => "+",
        "sub" | "sub.ovf" | "sub.ovf.un" => "-",
        "mul" | "mul.ovf" | "mul.ovf.un" => "*",
        "div" | "div.un" => "/",
        "rem" | "rem.un" => "%",
        "and" => "&",
        "or" => "|",
        "xor" => "^",
        "shl" => "<<",
        "shr" | "shr.un" => ">>",
        "ceq" => "==",
        "cgt" | "cgt.un" => ">",
        "clt" | "clt.un" => "<",
        _ => return None,
    })
}

fn branch_condition(opcode: &str) -> Option<&'static str> {
    Some(match opcode {
        "beq" | "beq.s" => "==",
        "bne.un" | "bne.un.s" => "!=",
        "bge" | "bge.s" | "bge.un" | "bge.un.s" => ">=",
        "bgt" | "bgt.s" | "bgt.un" | "bgt.un.s" => ">",
        "ble" | "ble.s" | "ble.un" | "ble.un.s" => "<=",
        "blt" | "blt.s" | "blt.un" | "blt.un.s" => "<",
        _ => return None,
    })
}

fn literal(opcode: &str, operand: &Operand) -> Option<String> {
    let short = match opcode {
        "ldc.i4.m1" => Some("-1"),
        "ldc.i4.0" => Some("0"),
        "ldc.i4.1" => Some("1"),
        "ldc.i4.2" => Some("2"),
        "ldc.i4.3" => Some("3"),
        "ldc.i4.4" => Some("4"),
        "ldc.i4.5" => Some("5"),
        "ldc.i4.6" => Some("6"),
        "ldc.i4.7" => Some("7"),
        "ldc.i4.8" => Some("8"),
        "ldnull" => Some("null"),
        _ => None,
    };
    if let Some(v) = short {
        return Some(v.to_string());
    }
    match (opcode, operand) {
        ("ldc.i4" | "ldc.i4.s" | "ldc.i8", Operand::Int(v)) => Some(v.to_string()),
        ("ldc.r4" | "ldc.r8", Operand::Float(f)) => Some(format!("{f:?}")),
        _ => None,
    }
}

fn element_type(opcode: &str) -> Option<String> {
    let base = opcode.trim_end_matches(".un");
    let rest = base.strip_prefix("ldelem.").or_else(|| base.strip_prefix("stelem."))?;
    Some(rest.to_string())
}

struct Stack {
    items: Vec<String>,
}

impl Stack {
    fn push(&mut self, v: String) {
        if self.items.len() < MAX_STACK {
            self.items.push(v);
        }
    }

    fn pop(&mut self) -> String {
        self.items.pop().unwrap_or_else(|| "?".to_string())
    }
}

/// Render decoded instructions into pseudo-C#.
pub fn render(instrs: &[Instr], params: &[String], locals: &[String], max_lines: usize, hooks: &Hooks<'_>) -> Rendered {
    let targets: BTreeSet<u32> = instrs
        .iter()
        .filter_map(|i| match &i.operand {
            Operand::Targets(t) => Some(t.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect();
    let mut out = Rendered { complete: true, ..Rendered::default() };
    let mut stack = Stack { items: Vec::new() };

    // One label per branch-target offset, whether or not that instruction is itself a branch.
    let label = |il: u32, out: &mut Rendered| {
        if out.lines.len() < max_lines {
            out.lines.push(Line { il, text: format!("IL_{il:04x}: ;") });
        } else {
            out.complete = false;
        }
    };
    let stmt = |il: u32, text: String, out: &mut Rendered| {
        if out.lines.len() < max_lines {
            out.lines.push(Line { il, text });
        } else {
            out.complete = false;
        }
    };

    for i in instrs {
        if targets.contains(&i.offset) {
            label(i.offset, &mut out);
        }
        let op = i.opcode;

        if let Some(v) = literal(op, &i.operand) {
            stack.push(v);
            continue;
        }
        if let Some(rest) = op.strip_prefix("ldarg.").or_else(|| op.strip_prefix("ldloc."))
            && let Ok(n) = rest.parse::<usize>()
        {
            if op.starts_with("ldarg") {
                stack.push(arg_name(params, n));
            } else {
                stack.push(local_name(locals, n));
            }
            continue;
        }
        if let Some(rest) = op.strip_prefix("stloc.")
            && let Ok(n) = rest.parse::<usize>()
        {
            let v = stack.pop();
            stmt(i.offset, format!("{} = {v};", local_name(locals, n)), &mut out);
            continue;
        }

        match (op, &i.operand) {
            ("ldarg.s", Operand::Int(v)) => stack.push(arg_name(params, index(*v))),
            ("ldarga.s", Operand::Int(v)) => stack.push(format!("&{}", arg_name(params, index(*v)))),
            ("starg.s", Operand::Int(v)) => {
                let val = stack.pop();
                stmt(i.offset, format!("{} = {val};", arg_name(params, index(*v))), &mut out);
            }
            ("ldloc.s", Operand::Int(v)) => stack.push(local_name(locals, index(*v))),
            ("ldloca.s", Operand::Int(v)) => stack.push(format!("&{}", local_name(locals, index(*v)))),
            ("stloc.s", Operand::Int(v)) => {
                let val = stack.pop();
                stmt(i.offset, format!("{} = {val};", local_name(locals, index(*v))), &mut out);
            }
            ("ldstr", Operand::Token(tok)) => stack.push((hooks.string)(*tok)),
            ("call" | "callvirt" | "newobj", Operand::Token(tok)) => {
                let shape = (hooks.call)(*tok);
                let name = display_name(&shape.name);
                let mut args: Vec<String> = (0..shape.args).map(|_| stack.pop()).collect();
                args.reverse();
                let list = args.join(", ");
                // `&local` is a by-ref receiver (`ldloca` then an instance call), which C# writes
                // as the local itself.
                let expr = if op == "newobj" {
                    format!("new {name}({list})")
                } else if shape.has_this {
                    let this = stack.pop();
                    format!("{}.{name}({list})", this.strip_prefix('&').unwrap_or(&this))
                } else {
                    format!("{name}({list})")
                };
                if op == "newobj" || shape.returns_value {
                    stack.push(expr);
                } else {
                    stmt(i.offset, format!("{expr};"), &mut out);
                }
            }
            ("calli", _) => {
                let _ = stack.pop();
                out.unhandled.push(format!("IL_{:04x}: calli", i.offset));
                stack.push("?".into());
            }
            ("ldftn" | "ldvirtftn", Operand::Token(tok)) => {
                let shape = (hooks.call)(*tok);
                stack.push(format!("&{}", display_name(&shape.name)));
            }
            ("ldtoken", Operand::Token(tok)) => {
                let name = match i.kind {
                    OperandKind::Method => (hooks.call)(*tok).name,
                    OperandKind::Field => display_name(&(hooks.field)(*tok)),
                    _ => display_name(&(hooks.ty)(*tok)),
                };
                stack.push(format!("typeof({name})"));
            }
            ("ldfld" | "ldflda", Operand::Token(tok)) => {
                let obj = stack.pop();
                let field = display_name(&(hooks.field)(*tok));
                stack.push(format!("{obj}.{field}"));
            }
            ("stfld", Operand::Token(tok)) => {
                let val = stack.pop();
                let obj = stack.pop();
                let field = display_name(&(hooks.field)(*tok));
                stmt(i.offset, format!("{obj}.{field} = {val};"), &mut out);
            }
            ("ldsfld", Operand::Token(tok)) => stack.push(display_name(&(hooks.field)(*tok))),
            ("stsfld", Operand::Token(tok)) => {
                let val = stack.pop();
                stmt(i.offset, format!("{} = {val};", display_name(&(hooks.field)(*tok))), &mut out);
            }
            ("box" | "unbox" | "unbox.any" | "castclass" | "newarr" | "initobj", Operand::Token(tok)) => {
                let ty = display_name(&(hooks.ty)(*tok));
                match op {
                    "castclass" | "unbox.any" => {
                        let v = stack.pop();
                        stack.push(format!("({ty}){v}"));
                    }
                    "box" => {
                        let v = stack.pop();
                        stack.push(format!("(object)({ty}){v}"));
                    }
                    "newarr" => {
                        let n = stack.pop();
                        stack.push(format!("new {ty}[{n}]"));
                    }
                    "initobj" => {
                        let p = stack.pop();
                        stmt(i.offset, format!("{p} = default({ty});"), &mut out);
                    }
                    _ => {
                        let v = stack.pop();
                        stack.push(format!("({ty}*){v}"));
                    }
                }
            }
            ("isinst", Operand::Token(tok)) => {
                let v = stack.pop();
                stack.push(format!("({v} is {})", display_name(&(hooks.ty)(*tok))));
            }
            ("ldlen", _) => {
                let a = stack.pop();
                stack.push(format!("{a}.Length"));
            }
            ("dup", _) => {
                let top = stack.items.last().cloned().unwrap_or_else(|| "?".into());
                stack.push(top);
            }
            ("pop", _) => {
                let _ = stack.pop();
            }
            ("neg", _) => {
                let v = stack.pop();
                stack.push(format!("(-{v})"));
            }
            ("not", _) => {
                let v = stack.pop();
                stack.push(format!("(~{v})"));
            }
            (
                "ldind.i1" | "ldind.u1" | "ldind.i2" | "ldind.u2" | "ldind.i4" | "ldind.u4" | "ldind.i8" | "ldind.i" | "ldind.r4" | "ldind.r8" | "ldind.ref"
                | "ldobj",
                _,
            ) => {
                let p = stack.pop();
                stack.push(format!("*{p}"));
            }
            ("stind.ref" | "stind.i1" | "stind.i2" | "stind.i4" | "stind.i8" | "stind.r4" | "stind.r8" | "stobj", _) => {
                let val = stack.pop();
                let p = stack.pop();
                stmt(i.offset, format!("*{p} = {val};"), &mut out);
            }
            ("cpobj", _) => {
                let _ = (stack.pop(), stack.pop());
            }
            ("ret", _) => {
                if let Some(v) = stack.items.pop() {
                    stmt(i.offset, format!("return {v};"), &mut out);
                } else {
                    stmt(i.offset, "return;".into(), &mut out);
                }
                stack.items.clear();
            }
            ("throw", _) => {
                let v = stack.pop();
                stmt(i.offset, format!("throw {v};"), &mut out);
                stack.items.clear();
            }
            ("rethrow", _) => stmt(i.offset, "throw;".into(), &mut out),
            ("endfinally" | "endfilter", _) => stmt(i.offset, format!("// {op}"), &mut out),
            ("br" | "br.s" | "leave" | "leave.s", Operand::Targets(t)) => {
                if let Some(t) = t.first() {
                    stmt(i.offset, format!("goto IL_{t:04x};"), &mut out);
                }
            }
            ("brtrue" | "brtrue.s" | "brfalse" | "brfalse.s", Operand::Targets(t)) => {
                let cond = stack.pop();
                let shown = if op.starts_with("brfalse") { format!("!({cond})") } else { cond };
                if let Some(t) = t.first() {
                    stmt(i.offset, format!("if ({shown}) goto IL_{t:04x};"), &mut out);
                }
            }
            ("switch", Operand::Targets(t)) => {
                let v = stack.pop();
                let list = t.iter().map(|x| format!("IL_{x:04x}")).collect::<Vec<_>>().join(", ");
                stmt(i.offset, format!("switch ({v}) -> [{list}]"), &mut out);
            }
            _ => {
                if let Some(sym) = binary_op(op) {
                    let b = stack.pop();
                    let a = stack.pop();
                    stack.push(format!("({a} {sym} {b})"));
                } else if let Some(cond) = branch_condition(op) {
                    let b = stack.pop();
                    let a = stack.pop();
                    if let Operand::Targets(t) = &i.operand
                        && let Some(t) = t.first()
                    {
                        stmt(i.offset, format!("if ({a} {cond} {b}) goto IL_{t:04x};"), &mut out);
                    }
                } else if op.starts_with("conv.") {
                    let ty = conv_type(op);
                    let v = stack.pop();
                    stack.push(format!("(unchecked(({ty}){v}))"));
                } else if let Some(ty) = element_type(op) {
                    if op.starts_with("ldelem") {
                        let idx = stack.pop();
                        let arr = stack.pop();
                        stack.push(format!("(({ty}){arr}[{idx}])"));
                    } else {
                        let val = stack.pop();
                        let idx = stack.pop();
                        let arr = stack.pop();
                        stmt(i.offset, format!("{arr}[{idx}] = {val};"), &mut out);
                    }
                } else if matches!(op, "nop" | "break" | "tail." | "volatile." | "readonly." | "constrained." | "unaligned." | "no.") {
                    // prefixes and padding carry no value
                } else {
                    out.unhandled.push(format!("IL_{:04x}: {op}", i.offset));
                    stmt(i.offset, format!("// {op} (not rendered)"), &mut out);
                }
            }
        }
    }

    out.stack_left = stack.items.len();
    if out.stack_left > 0 {
        out.unhandled.push(format!("unbalanced: {} value(s) left on the stack", out.stack_left));
    }
    out
}

fn index(v: i64) -> usize {
    usize::try_from(v.max(0)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instr(offset: u32, opcode: &'static str, kind: OperandKind, operand: Operand) -> Instr {
        Instr { offset, opcode, kind, operand, float32_bits: None }
    }

    /// The names one rendered method needs, kept in one place so a test only says what it renders.
    struct Fixtures {
        call: Box<dyn Fn(u32) -> CallShape>,
        field: Box<dyn Fn(u32) -> String>,
        ty: Box<dyn Fn(u32) -> String>,
        string: Box<dyn Fn(u32) -> String>,
    }

    impl Fixtures {
        fn hooks(&self) -> Hooks<'_> {
            Hooks { call: &*self.call, field: &*self.field, ty: &*self.ty, string: &*self.string }
        }
    }

    fn fixtures() -> Fixtures {
        Fixtures {
            call: Box::new(move |tok: u32| match tok {
                1 => CallShape { name: "System.Console::WriteLine(string)".into(), args: 1, has_this: false, returns_value: false },
                2 => CallShape { name: "App::name".into(), args: 0, has_this: true, returns_value: true },
                _ => CallShape { name: "App::total(int)".into(), args: 1, has_this: true, returns_value: true },
            }),
            field: Box::new(|_tok: u32| "App::_total".to_string()),
            ty: Box::new(|_tok: u32| "System.Int32".to_string()),
            string: Box::new(|tok: u32| format!("\"s{}\"", tok & 0xffff)),
        }
    }

    #[test]
    fn folds_a_static_call_with_its_argument() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![
            instr(0, "ldstr", OperandKind::String, Operand::Token(0x7000_0001)),
            instr(5, "call", OperandKind::Method, Operand::Token(1)),
            instr(10, "ret", OperandKind::None, Operand::None),
        ];
        let out = render(&code, &[], &[], 100, &h);
        assert_eq!(out.lines[0].text, "System.Console.WriteLine(\"s1\");");
        assert_eq!(out.lines[1].text, "return;");
        assert!(out.unhandled.is_empty(), "{:?}", out.unhandled);
        assert!(out.complete);
    }

    #[test]
    fn renders_instance_getter_into_a_local() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![
            instr(0, "ldarg.0", OperandKind::None, Operand::None),
            instr(1, "call", OperandKind::Method, Operand::Token(2)),
            instr(6, "stloc.0", OperandKind::None, Operand::None),
            instr(7, "ldloc.0", OperandKind::None, Operand::None),
            instr(8, "ret", OperandKind::None, Operand::None),
        ];
        let out = render(&code, &["this".into()], &["v".into()], 100, &h);
        assert_eq!(out.lines[0].text, "v = this.App.name();");
        assert_eq!(out.lines[1].text, "return v;");
    }

    /// `ldloca` then an instance call is a by-ref receiver, which C# writes as the local.
    #[test]
    fn a_by_ref_receiver_drops_the_address_of() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![
            instr(0, "ldloca.s", OperandKind::ShortI, Operand::Int(0)),
            instr(2, "call", OperandKind::Method, Operand::Token(2)),
            instr(7, "ret", OperandKind::None, Operand::None),
        ];
        let out = render(&code, &["n".into()], &["n".into()], 100, &h);
        assert_eq!(out.lines[0].text, "return n.App.name();");
    }

    #[test]
    fn conditional_branch_becomes_a_guarded_goto() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![
            instr(0, "ldarg.0", OperandKind::None, Operand::None),
            instr(1, "ldc.i4.0", OperandKind::None, Operand::None),
            instr(2, "beq.s", OperandKind::ShortBr, Operand::Targets(vec![7])),
            instr(4, "ldc.i4.1", OperandKind::None, Operand::None),
            instr(5, "call", OperandKind::Method, Operand::Token(1)),
            instr(7, "ret", OperandKind::None, Operand::None),
        ];
        let out = render(&code, &["arg0".into()], &[], 100, &h);
        assert!(out.lines.iter().any(|l| l.text == "if (arg0 == 0) goto IL_0007;"), "{:?}", out.lines);
        assert!(out.lines.iter().any(|l| l.text == "IL_0007: ;"), "{:?}", out.lines);
    }

    #[test]
    fn unknown_opcode_is_reported_not_invented() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![instr(0, "cpblk", OperandKind::None, Operand::None)];
        let out = render(&code, &[], &[], 100, &h);
        assert_eq!(out.unhandled, vec!["IL_0000: cpblk".to_string()]);
        assert_eq!(out.lines[0].text, "// cpblk (not rendered)");
    }

    #[test]
    fn arithmetic_folds_into_one_expression() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![
            instr(0, "ldc.i4.2", OperandKind::None, Operand::None),
            instr(1, "ldc.i4.3", OperandKind::None, Operand::None),
            instr(2, "mul", OperandKind::None, Operand::None),
            instr(3, "ret", OperandKind::None, Operand::None),
        ];
        let out = render(&code, &[], &[], 100, &h);
        assert_eq!(out.lines[0].text, "return (2 * 3);");
    }

    /// A field write keeps its receiver and drops the resolver's `::` and parameter list.
    #[test]
    fn field_write_names_the_receiver() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![
            instr(0, "ldarg.0", OperandKind::None, Operand::None),
            instr(1, "ldarg.1", OperandKind::None, Operand::None),
            instr(2, "stfld", OperandKind::Field, Operand::Token(0x0400_0001)),
            instr(7, "ret", OperandKind::None, Operand::None),
        ];
        let out = render(&code, &["this".into(), "x".into()], &[], 100, &h);
        assert_eq!(out.lines[0].text, "this.App._total = x;");
    }

    #[test]
    fn metadata_names_display_as_c_sharp() {
        assert_eq!(display_name("System.Console::WriteLine(string, object)"), "System.Console.WriteLine");
        assert_eq!(display_name("List<int>::Add(T)"), "List<int>.Add");
        assert_eq!(display_name("App::_total"), "App._total");
        assert_eq!(display_name("Main"), "Main");
    }

    #[test]
    fn line_cap_marks_the_rendering_incomplete() {
        let f = fixtures();
        let h = f.hooks();
        let code = vec![
            instr(0, "ldc.i4.1", OperandKind::None, Operand::None),
            instr(1, "stloc.0", OperandKind::None, Operand::None),
            instr(2, "ldc.i4.2", OperandKind::None, Operand::None),
            instr(3, "stloc.1", OperandKind::None, Operand::None),
            instr(4, "ret", OperandKind::None, Operand::None),
        ];
        let all = render(&code, &[], &["a".into(), "b".into()], 100, &h);
        assert_eq!(all.lines.len(), 3, "{:?}", all.lines);
        assert!(all.complete);
        let cap = render(&code, &[], &["a".into(), "b".into()], 1, &h);
        assert!(!cap.complete);
        assert_eq!(cap.lines.len(), 1);
    }
}
