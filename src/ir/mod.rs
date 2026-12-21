use std::array;
use std::collections::{HashMap, HashSet};

use crate::Symbol;
use crate::asm::{Layout, Program};
use crate::ir::parser::parse_defs;
use std::sync::Arc;

mod parser;
pub use parser::parse;


#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IRConst {
    Array(Vec<Self>),
    Literal(i64),
    RefFunc(Symbol)
}

pub trait IRBuiltin {
    fn returns_value(&self) -> bool;

    fn compile(&self, args: &Vec<IRExpr>, env: &mut Env);
}

#[derive(Clone, Copy, Debug)]
pub enum IRBinop {
    Add,
    Sub,
    Mul,
    Div,
}

impl IRBuiltin for IRBinop {
    fn returns_value(&self) -> bool { true }
    fn compile(&self, args: &Vec<IRExpr>, env: &mut Env) {
        let a = &args[0];
        let b = &args[1];
        match self {
            Self::Add => {
                a.compile(env, false);
                b.compile(env, false);
                env.pop("SP", "T1");
                env.pop("SP", "T0");
                env.add("T1", "T0");
                env.push("T0", "SP");
            }
            Self::Sub => {
                a.compile(env, false);
                b.compile(env, false);
                env.pop("SP", "T1");
                env.pop("SP", "T0");
                env.sub("T1", "T0");
                env.push("T0", "SP");
            },
            Self::Mul => {
                a.compile(env, false);
                b.compile(env, false);
                env.pop("SP", "T1");
                env.pop("SP", "T2");
                env.zero("T0");
                let loop_label = env.get_fresh_label("mul_loop");
                let done_label = env.get_fresh_label("mul_loop_done");
                let flip_label = env.get_fresh_label("mul_flip");
                let start_label = env.get_fresh_label("mul_start");
                env.emit(format!("0 T2 {flip_label}"));
                env.emit(format!("0 0 {start_label}"));
                env.emit(format!("{flip_label}:"));
                env.zero("T0");
                env.sub("T2", "T0");
                env.copy("T0", "T2");      // T2 = -T2
                env.zero("T0");
                env.sub("T1", "T0");
                env.copy("T0", "T1");      // T1 = -T1
                env.emit(format!("{start_label}:"));
                env.zero("T0");
                env.emit(format!("{loop_label}:"));
                env.emit(format!("0 T2 {done_label}"));
                env.add("T1", "T0");
                env.sub("1", "T2");
                env.emit(format!("0 0 {loop_label}"));
                env.emit(format!("{done_label}:"));
                env.push("T0", "SP")
            },
            Self::Div => {
                todo!()
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum IRUnop {
    Neg,
    Lez,
    Gtz,
}

impl IRBuiltin for IRUnop {
    fn returns_value(&self) -> bool { true }
    fn compile(&self, args: &Vec<IRExpr>, env: &mut Env) {
        let a = &args[0];
        match self {
            Self::Neg => {
                a.compile(env, false);
                env.pop("SP", "T0");
                env.zero("T1");
                env.sub("T0", "T1");
                env.push("T1", "SP");
            }
            Self::Lez => {
                a.compile(env, false);
                env.pop("SP", "T0");
                let true_label = env.get_fresh_label("is_lez");
                let done_label = env.get_fresh_label("is_lez_done");
                env.emit(format!("0 T0 {true_label}"));
                env.push("0", "SP");
                env.emit(format!("0 0 {done_label}"));
                env.emit(format!("{true_label}:"));
                env.push("1", "SP");
                env.emit(format!("{done_label}:"));
            },
            Self::Gtz => {
                a.compile(env, false);
                env.pop("SP", "T0");
                let false_label = env.get_fresh_label("is_gtz");
                let done_label = env.get_fresh_label("is_gtz_done");
                env.emit(format!("0 T0 {false_label}"));
                env.push("1", "SP");
                env.emit(format!("0 0 {done_label}"));
                env.emit(format!("{false_label}:"));
                env.push("0", "SP");
                env.emit(format!("{done_label}:"));
            },
        }
    }
}

pub struct PutChar;
impl IRBuiltin for PutChar {
    fn returns_value(&self) -> bool { false }
    fn compile(&self, args: &Vec<IRExpr>, env: &mut Env) {
        let a = &args[0];
        a.compile(env, false);
        env.pop("SP", "T0");
        env.emit("T0 IO");
    }
}

pub struct GetChar;
impl IRBuiltin for GetChar {
    fn returns_value(&self) -> bool { true }
    fn compile(&self, _args: &Vec<IRExpr>, env: &mut Env) {
        env.emit("IO T0");
        env.push("T0", "SP");
    }
}

pub struct Exit;
impl IRBuiltin for Exit {
    fn returns_value(&self) -> bool { false }
    fn compile(&self, _args: &Vec<IRExpr>, env: &mut Env) {
        env.emit("0 0 HALT");
    }
}

impl IRConst {
    fn size(&self) -> i64 {
        match self {
            Self::Array(vals) => vals.iter().map(Self::size).sum(),
            _ => 1
        }
    }

    fn is_array(&self) -> bool {
        matches!(self, IRConst::Array(_))
    }

    fn flatten(self) -> Self {
        match self {
            Self::Array(_) => {
                let mut result = vec![];
                self.flatten_helper(&mut result);
                Self::Array(result)
            }
            _ => self
        }
    }

    fn flatten_helper(self, result: &mut Vec<Self>) {
        match self {
            Self::Array(vals) => {
                for val in vals {
                    val.flatten_helper(result)
                }
            }
            _ => result.push(self)
        }
    }

    pub fn compile(&self, env: &mut Env) {
        match self {
            Self::Literal(x) => env.push(&x.to_string(), "SP"),
            Self::Array(vals) => {
                for val in vals {
                    val.compile(env);
                }
            }
            // Self::RefVar(x) if env.has_local(x) => {
            //     env.copy("FP", "T0");
            //     env.copy(&env.get_var_fp_offset(x).to_string(), "T1");
            //     env.add("T1", "T0");
            //     env.push("T0", "SP")
            // }
            // Self::RefVar(x) => env.push(&format!("&{x}"), "SP"),
            Self::RefFunc(name) => env.push(&format!("&@{name}"), "SP")
        }
    }

    fn to_asm(&self) -> String {
        match self {
            Self::Literal(x) => x.to_string(),
            Self::Array(vals) => {
                "{".to_owned() + &vals.iter().map(Self::to_asm).collect::<Vec<_>>().join(",") + "}"
            }
            Self::RefFunc(name) => format!("&@{name}")
        }
    }
}

#[derive(Clone)]
pub enum IRExpr {
    Const(IRConst),
    Builtin(Arc<dyn IRBuiltin>, Vec<Self>),
    Var(Symbol),
    Call(Box<Self>, Vec<Self>),
    Load(Box<Self>),
    // Index(Box<Self>, Box<Self>),
    RefVar(Symbol),
    // RefIndex(Box<Self>, Box<Self>),
}

impl IRExpr {
    fn size(&self) -> i64 {
        match self {
            Self::Const(val) => val.size(),
            _ => 1,
        }
    }

    fn is_const_array(&self) -> bool {
        match self {
            Self::Const(IRConst::Array(val)) => true,
            _ => false
        }
    }

    fn collect_arrays<'a>(&'a self, arrays: &mut Vec<&'a IRConst>) {
        match self {
            Self::Const(val) if val.is_array() => {
                arrays.push(val);
            }
            Self::Builtin(_op, args) => {
                for arg in args {
                    arg.collect_arrays(arrays);
                }
            }
            Self::Call(val, args) => {
                val.collect_arrays(arrays);
                for arg in args {
                    arg.collect_arrays(arrays);
                }
            }
            Self::Load(val) => {
                val.collect_arrays(arrays);
            }
            _ => {}
        }
    }

    pub fn compile(&self, env: &mut Env, trash: bool) {
        match self {
            Self::Const(val) if val.is_array() && !trash => {
                let offset = env.get_const_fp_offset(val).expect("array literal was not collected");
                env.copy("FP", "T0");
                env.add(&offset.to_string(), "T0");
                env.push("T0", "SP");
                if let IRConst::Array(cells) = val.clone().flatten() {
                    for (i, cell) in cells.iter().enumerate() {
                        if i > 0 {
                            env.add("1", "T0");
                        }
                        env.store(&cell.to_asm(), "T0");
                    }
                }
            }
            Self::Const(val) if !trash => {
                val.compile(env);
            }

            Self::Builtin(op, args) => {
                op.compile(args, env);
                if trash && op.returns_value() {
                    env.sub("1", "SP");
                } else if !trash && !op.returns_value() {
                    env.push("0", "SP");
                }
            },

            Self::Var(name) if !trash => {
                if env.has_local(name) {
                    env.index_load("FP", &env.get_var_fp_offset(name).to_string(), "T0");
                    env.push("T0", "SP");
                } else if env.p.has_var(name) {
                    env.push(name.as_ref(), "SP");
                } else {
                    panic!("{name} is not defined")
                }
            }

            Self::Call(val, args) => {
                for arg in args {
                    arg.compile(env, false);
                }
                val.compile(env, false);
                env.pop("SP", "T0");
                env.call("SP", "T0");
                env.sub(&args.len().to_string(), "SP");
                if !trash {
                    env.push("RET", "SP");
                }
            }
            Self::Load(ptr) => {
                if !trash {
                    ptr.compile(env, false);
                    env.pop("SP", "T0");
                    env.load("T0", "T1");
                    env.push("T1", "SP");
                }
            }
            // Self::Index(ptr, idx) if !trash => {
            //     // let ptr_tmp = env.get_fresh_temp("ptr", 0);
            //     // let idx_tmp = env.get_fresh_temp("idx", 0);
            //     // ptr.compile(&ptr_tmp, env);
            //     // idx.compile(&idx_tmp, env);
            //     // env.add(&idx_tmp, &ptr_tmp);
            //     // env.load(&ptr_tmp, dst);

            //     ptr.compile(env, false);
            //     idx.compile(env, false);
            //     env.pop("SP", "T0");
            //     env.pop("SP", "T1");
            //     env.add("T1", "T0");
            //     env.load("T0", "T1");
            //     env.push("T1", "SP");
            // }
            Self::RefVar(x) if env.has_local(x) => {
                env.copy("FP", "T0");
                env.copy(&env.get_var_fp_offset(x).to_string(), "T1");
                env.add("T1", "T0");
                env.push("T0", "SP")
            }
            Self::RefVar(x) => env.push(&format!("&{x}"), "SP"),

            // Self::RefIndex(ptr, idx) => {
            //     ptr.compile(env, false);
            //     idx.compile(env, false);
            //     env.pop("SP", "T0");
            //     env.pop("SP", "T1");
            //     env.add("T1", "T0");
            //     env.push("T0", "SP");
            // }

            _ => {}
        }
    }
}

#[derive(Clone)]
pub enum IRStmt {
    If(Box<IRExpr>, Vec<Self>, Vec<Self>),
    While(Box<IRExpr>, Vec<Self>),
    Expr(IRExpr),
    Return(IRExpr),
    Break,
    Continue,
    Store(Box<IRExpr>, Box<IRExpr>),
    Let(Vec<(Symbol, IRExpr)>, Vec<Self>),
    Nop,
}

impl IRStmt {
    fn collect_arrays<'a>(&'a self, arrays: &mut Vec<&'a IRConst>) {
        use IRStmt::*;
        match self {
            If(cond, then, else_) => {
                cond.collect_arrays(arrays);
                for stmt in then {
                    stmt.collect_arrays(arrays);
                }
                for stmt in else_ {
                    stmt.collect_arrays(arrays);
                }
            }

            While(cond, body) => {
                cond.collect_arrays(arrays);
                for stmt in body {
                    stmt.collect_arrays(arrays);
                }
            }

            Return(e) | Expr(e) => {
                e.collect_arrays(arrays);
            }
            Store(a, b) => {
                a.collect_arrays(arrays);
                b.collect_arrays(arrays);
            }
            Continue | Break => {},
            
            Let(names, body) => {
                for (_var, val) in names {
                    val.collect_arrays(arrays);
                }
                for stmt in body {
                    stmt.collect_arrays(arrays);
                }
            }

            Nop => {}
        }
    }

    fn compile(&self, env: &mut Env) {
        use IRStmt::*;
        match self {
            If(cond, then, else_) => {
                // let cond_temp = env.get_fresh_temp("if_cond", 0);
                let then_label = env.get_fresh_label("if_then");
                let else_label = env.get_fresh_label("if_else");
                let end_label = env.get_fresh_label("if_end");
                cond.compile(env, false);
                env.pop("SP", "T0");
                env.jump_if_zero("T0", &else_label);
                env.emit(format!("{then_label}:"));
                for stmt in then {
                    stmt.compile(env);
                }
                env.emit(format!("0 0 {end_label}"));
                env.emit(format!("{else_label}:"));
                for stmt in else_ {
                    stmt.compile(env);
                }
                env.emit(format!("{end_label}:"));
            }
            While(cond, body) => {
                let start_label = env.get_fresh_label("while_start");
                // let cond_temp = env.get_fresh_temp("while_cond", 0);
                let body_label = env.get_fresh_label("while_body");
                let done_label = env.get_fresh_label("while_end");
                env.loop_start_stack.push(start_label.clone());
                env.loop_end_stack.push(done_label.clone());
                env.loop_local_size.push(env.local_size);
                env.emit(format!("{start_label}:"));
                cond.compile(env, false);
                env.pop("SP", "T0");
                // env.emit(format!("0 T0 {done_label}"));
                // env.copy("0", "T1");
                // env.emit(format!("T0 T1 {done_label}"));
                env.jump_if_zero("T0", &done_label);
                env.emit(format!("{body_label}:"));
                for stmt in body {
                    stmt.compile(env);
                }
                env.emit(format!("0 0 {start_label}"));
                env.emit(format!("{done_label}:"));
                env.loop_start_stack.pop();
                env.loop_end_stack.pop();
                env.loop_local_size.pop();
            }

            Break => {
                let target = env.loop_end_stack.last().unwrap().clone();
                let local_size = env.loop_local_size.last().unwrap();
                let new_local_size = env.local_size;
                env.sub(&format!("{}", new_local_size - local_size), "SP");
                env.emit(format!("0 0 {target}"));
            }
            Continue => {
                let target = env.loop_start_stack.last().unwrap().clone();
                let local_size = env.loop_local_size.last().unwrap();
                let new_local_size = env.local_size;
                env.sub(&format!("{}", new_local_size - local_size), "SP");
                env.emit(format!("0 0 {target}"));
            }
            Return(expr) => {
                expr.compile(env, false);
                env.pop("SP", "RET");
                env.emit(format!("0 0 @{}_end", env.current_function.as_ref().unwrap()));
            }
            Expr(expr) => {
                // expr.compile("TRASH", env);
                expr.compile(env, true);
            }

            Let(vars, body) => {
                let locals = env.locals.clone();
                let local_size = env.local_size;
                for (var, val) in vars {
                    // if let IRExpr::Const(c) = val && c.is_array() {
                    //     c.compile(env);                                  // pushes the cells
                    //     env.copy("SP", "T0");
                    //     env.sub(&(c.size() - 1).to_string(), "T0");
                    //     env.push("T0", "SP");                            // the pointer
                    //     env.declare_local(var.clone(), c.size() + 1);
                    // } else {
                    // }
                    val.compile(env, false);
                    env.declare_local(var.clone(), 1);
                }
                for stmt in body {
                    stmt.compile(env);
                }
                let new_local_size = env.local_size;
                env.sub(&format!("{}", new_local_size - local_size), "SP");

                env.locals = locals;
                env.local_size = local_size;
            }

            Store(dst_ptr, src) => {
                src.compile(env, false);
                dst_ptr.compile(env, false);
                env.pop("SP", "T0");
                env.pop("SP", "T1");
                env.store("T1", "T0");
            }

            Nop => {}
        }
    }
}

pub struct IRProgram(pub Vec<IRDef>);

impl IRProgram {
    pub fn new(code: impl AsRef<str>) -> Self {
        let code = code.as_ref();
        Self(parse_defs("internal", code).expect("Could not parse file"))
    }
    
    pub fn compile(&self, stack_size: usize) -> Program {
        let mut env = Env::new();
        env.declare_stack(stack_size);
        for def in &self.0 {
            def.compile(&mut env);
        }
        env.p
    }
}

impl From<Vec<IRDef>> for IRProgram {
    fn from(code: Vec<IRDef>) -> Self {
        Self(code)
    }
}

#[derive(Clone)]
pub enum IRDef {
    Func(IRFunc),
    Static(Symbol, IRConst),
}

impl IRDef {
    pub fn compile(&self, env: &mut Env) {
        match self {
            Self::Func(func) => {
                // for arg in args {
                //     env.emit(format!("{arg} = 0"));
                // }
                func.compile(env);
            }

            Self::Static(name, c) if matches!(c, IRConst::Array(_)) => {
                env.declare_static(name.clone(), c.clone());
                let temp = env.get_fresh_temp(name.as_ref(), 0);
                env.emit(format!("{temp} = {}", c.to_asm()));
                env.emit(format!("{name} = &{temp}"));
            }

            Self::Static(name, c) => {
                env.declare_static(name.clone(), c.clone());
                env.emit(format!("{name} = {}", c.to_asm()));
            }
        }
    }
}

#[derive(Clone)]
pub struct IRFunc {
    name: Symbol,
    args: Vec<Symbol>,
    body: Vec<IRStmt>,
}

impl IRFunc {
    pub fn new<T>(name: impl Into<Symbol>, args: impl IntoIterator<Item=T>, body: impl IntoIterator<Item=IRStmt>) -> Self where T: Into<Symbol> {
        Self {
            name: name.into(),
            args: args.into_iter().map(Into::into).collect(),
            body: body.into_iter().collect(),
        }
    }

    pub fn frame_size(&self) -> i64 {
        self.args.len() as i64
    }

    pub(crate) fn compile(&self, e: &mut Env) {
        e.emit(format!("@{}:", self.name));
        e.current_function = Some(self.name.clone());
        e.locals.clear();
        e.local_constants.clear();
        e.local_size = 0;
        let n = self.args.len() as i64;
        for (i, arg) in self.args.iter().enumerate() {
            e.locals.insert(arg.clone(), -1 - (n - i as i64));
        }
        e.push("FP", "SP");
        e.copy("SP", "FP");


        let mut arrays = Vec::new();
        for stmt in &self.body {
            stmt.collect_arrays(&mut arrays);
        }
        for array in arrays {
            array.compile(e);
            e.declare_array(array);
        }

        // e.add(&self.frame_size().to_string(), "SP");   // reserve every local up front
        // body(self, e);
        for stmt in &self.body {
            stmt.compile(e);
        }

        IRStmt::Return(IRExpr::Const(IRConst::Literal(0))).compile(e);
        e.emit(format!("@{}_end:", self.name));

        e.copy("FP", "SP");
        e.pop("SP", "FP");
        e.ret("SP");
    }
}

pub struct Env {
    p: Program,
    label: u64,
    var: u64,
    local_size: i64,
    locals: HashMap<Symbol, i64>,
    local_constants: HashMap<*const IRConst, i64>,
    statics: HashMap<Symbol, IRConst>,
    loop_end_stack: Vec<String>,
    loop_start_stack: Vec<String>,
    loop_local_size: Vec<i64>,
    current_function: Option<Symbol>,
}

impl Env {
    pub fn new() -> Self {
        let mut result = Self {
            p: Program::new(),
            label: 0,
            var: 0,
            local_size: 0,
            locals: HashMap::new(),
            local_constants: HashMap::new(),
            statics: HashMap::new(),
            loop_start_stack: vec![],
            loop_end_stack: vec![],
            loop_local_size: vec![],
            current_function: None
        };
        result.emit("NEG = 0");
        result.emit("TRASH = 0");
        result.emit("RET = 0");
        result
    }

    fn declare_local(&mut self, name: impl Into<Symbol>, size: i64) {
        self.local_size += size;
        self.locals.insert(name.into(), self.local_size);
    }
    fn declare_static(&mut self, name: impl Into<Symbol>, val: IRConst) {
        self.statics.insert(name.into(), val);
    }

    fn declare_array(&mut self, constant: &IRConst) {
        let size = constant.size();
        self.local_constants.insert(constant as *const IRConst, self.local_size + 1);
        self.local_size += size;
    }

    pub fn get_const_fp_offset(&self, constant: &IRConst) -> Option<i64> {
        self.local_constants.get(&(constant as *const IRConst)).copied()
    }

    /// Jump to `target` when `x` is exactly zero; fall through otherwise. Uses T1.
    pub fn jump_if_zero(&mut self, x: &str, target: &str) {
        let nonpos = self.get_fresh_label("nonpos");
        let nonzero = self.get_fresh_label("nonzero");
        self.emit(format!("
            0 {x} {nonpos}      // x <= 0: zero or negative, look closer
            0 0 {nonzero}       // x > 0: true
        {nonpos}:
            T1 T1
            {x} T1 {target}     // T1 = -x; -x <= 0 here means x == 0
        {nonzero}:
        "));
    }

    fn has_local(&self, var: &Symbol) -> bool {
        self.locals.contains_key(var)
    }

    fn get_var_fp_offset(&self, name: &Symbol) -> i64 {
        *self.locals.get(name).unwrap()
    }

    fn declare_stack(&mut self, size: usize) {
        if !self.p.has_var("SP") {
            self.emit("T0 = 0");
            self.emit("T1 = 0");
            self.emit("T2 = 0");
            self.emit("T3 = 0");
            self.emit(format!("STACK = {{0; {size}}}"));
            self.emit(format!("SP = &STACK"));
            self.emit(format!("FP = 0"));
        }
    }

    pub fn emit(&mut self, code: impl AsRef<str>) {
        self.p.emit(code).unwrap()
    }

    pub fn get_fresh_label(&mut self, name: &str) -> String {
        let result = format!("@{name}{}", self.label);
        self.label += 1;
        result
    }

    pub fn get_fresh_temp(&mut self, name: &str, value: i64) -> String {
        let name = format!("t{}_{name}", self.var);
        self.var += 1;
        self.emit(format!("{name} = {value}\n"));
        name
    }

    pub fn load(&mut self, ptr: &str, dst: &str) {
        let l = self.get_fresh_label("load");
        self.emit(format!("
            NEG NEG
            {l}.src {l}.src
            {ptr} NEG
            NEG {l}.src
            NEG NEG
            {dst} {dst}
        {l}:
            #0 NEG
            NEG {dst}
        "));
    }

    pub fn index_load(&mut self, ptr: &str, idx: &str, dst: &str) {
        let tmp_ptr = self.get_fresh_temp("index_base", 0);
        self.copy(ptr, &tmp_ptr);
        self.add(idx, &tmp_ptr);
        self.load(&tmp_ptr, dst);
    }

    pub fn index_store(&mut self, src: &str, ptr: &str, idx: &str) {
        let tmp_ptr = self.get_fresh_temp("index_base", 0);
        self.copy(ptr, &tmp_ptr);
        self.add(idx, &tmp_ptr);
        self.store(src, &tmp_ptr);
    }

    pub fn jump_to(&mut self, func_ptr: &str) {
        let l = self.get_fresh_label("jump");
        self.emit(format!("
            NEG NEG
            {l}.jmp {l}.jmp
            {func_ptr} NEG
            NEG {l}.jmp
        {l}:
            NEG NEG #-1
        "));
    }

    pub fn push(&mut self, src: &str, ptr: &str) {
        self.add("1", ptr);
        self.store(src, ptr);
    }

    pub fn pop(&mut self, ptr: &str, dst: &str) {
        self.load(ptr, dst);
        self.sub("1", ptr);
    }

    pub fn call(&mut self, callstack: &str, func_ptr: &str) {
        let return_label = self.get_fresh_label("return");
        self.push(&format!("&{return_label}"), callstack);
        self.jump_to(func_ptr);
        self.emit(format!("{return_label}:"));
    }

    pub fn ret(&mut self, callstack: &str) {
        let return_label = self.get_fresh_temp("return", 0);
        self.pop(callstack, &return_label);
        self.jump_to(&return_label);
    }

    pub fn store(&mut self, src: &str, ptr: &str) {
        let clear = self.get_fresh_label("store_clear");
        let copy = self.get_fresh_label("store_copy");
        self.emit(format!("
            NEG NEG
            {clear}.src {clear}.src
            {clear}.dst {clear}.dst
            {copy}.dst {copy}.dst
            {ptr} NEG
            NEG {clear}.src
            NEG {clear}.dst
            NEG {copy}.dst
            NEG NEG
            {src} NEG
        {clear}:
            #0 #0 // Clear
        {copy}:
            NEG #0 // Copy
        "));
    }

    pub fn zero(&mut self, dst: &str) {
        self.emit(format!("{dst} {dst}"))
    }

    pub fn set(&mut self, n: i64, dst: &str) {
        if n == 0 {
            self.zero(dst);
            return;
        }
        self.emit(format!("{dst} {dst}\n{} {dst}", -n));
    }

    pub fn copy(&mut self, src: &str, dst: &str) {
        if src == dst {
            return;
        }

        self.emit(format!(r#"
            NEG NEG
            {dst} {dst}
            {src} NEG
            NEG {dst}
        "#));
    }

    pub fn addr_of(&mut self, src: &str, dst: &str) {
        self.emit(format!(r#"
            NEG NEG
            {dst} {dst}
            &{src} NEG
            NEG {dst}
        "#));
    }

    pub fn add(&mut self, src: &str, dst: &str) {
        self.emit(format!(r#"
            NEG NEG
            {src} NEG
            NEG {dst}
        "#));
    }

    pub fn sub(&mut self, src: &str, dst: &str) {
        self.emit(format!(r#"
            {src} {dst}
        "#));
    }

    pub fn layout(&self) -> Layout {
        self.p.layout()
    }

    pub fn assemble(&self) -> Vec<i64> {
        let layout = self.p.layout();
        self.p.assemble(&layout)
    }
}


#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

use crate::interpret;

use super::*;

    #[test]
    fn test_pointers() {
        let mut e = Env::new();

        e.emit(r#"
            TAPE={1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024}
            I = 5
            X = 0
            @main:
        "#);
        e.index_load("&TAPE", "I", "X");
        e.emit("X IO");

        e.index_load("&TAPE", "6", "X");
        e.emit("X IO");


        e.index_store("5", "&TAPE", "8");
        e.copy("8", "I");
        e.index_load("&TAPE", "I", "X");
        e.emit("X IO");

        e.emit("0 0 HALT");
        let mut output = vec![];
        let layout = e.layout();
        let mut memory = e.assemble();
        layout.annotate(&memory, &mut std::io::stdout());
        interpret(&mut memory, &mut VecDeque::new(), &mut output).unwrap();

        println!("{output:?}")
    }


    #[test]
    fn test_push() {
        let mut e = Env::new();

        e.emit(r#"
            stack_data={0;100}
            stack=&stack_data

            x = 0
            @main:
        "#);
        
        e.push("5", "stack");
        e.push("6", "stack");
        e.push("7", "stack");
        e.push("&@end", "stack");

        e.pop("stack", "x");
        e.emit("x IO");
        e.pop("stack", "x");
        e.emit("x IO");
        e.pop("stack", "x");
        e.emit("x IO");
        e.pop("stack", "x");
        e.emit("x IO\n0 0 HALT");

        e.emit("@end:");

        let mut output = vec![];
        let layout = e.layout();
        let mut memory = e.assemble();
        layout.annotate(&memory, &mut std::io::stdout());
        interpret(&mut memory, &mut VecDeque::new(), &mut output).unwrap();

        println!("{output:?}")
    }

    #[test]
    fn test_compile() {
        let code = r#"
        TEXT = "Hello world!\n"

        @main = () {
            @putnum(65536)
            putchar('\n')
            let i = 0,
                f = @putstr in {
                while @lt(i, 10) {
                    if @is_even(i) {
                        f("Even\n")
                    } else {
                        f("Odd\n")
                    }
                    &i <- i+1
                }
            }

            let i = 5 in {
                while i {
                    @putstr(TEXT)
                    &i <- i-1
                }
            }
            exit()
        }

        @lt = (a, b) {
            return gtz(b - a)
        }
        @le = (a, b) {
            return lez(a - b)
        }
        @gt = (a, b) {
            return @lt(b, a)
        }
        @ge = (a, b) {
            return @le(b, a)
        }

        @div = (n, d) {
            let q=0, r=0 in {
                @divrem(n, d, &q, &r)
                return q
            }
        }

        @rem = (n, d) {
            let q=0, r=0 in {
                @divrem(n, d, &q, &r)
                return r
            }
        }

        @divrem = (n, d, ^q, ^r) {
            let count = 0 in {
                while gtz(n - d) {
                    &count <- count + 1
                    &n <- n - d
                }
                ^q <- count
                ^r <- n
            }
        }

        @putnum = (n) {
            let r = 0 in {
                @divrem(n, 10, &n, &r)
                if @gt(n, 0) {
                    @putnum(n)
                }
                putchar(r + '0')
            }
        }

        @not = (x) {
            if x {
                return 0
            } else {
                return 1
            }
        }

        @is_even = (a) {
            if a {
                return @is_odd(a - 1)
            } else {
                return 1
            }
        }

        @is_odd = (a) {
            if a {
                return @is_even(a - 1)
            } else {
                return 0
            }
        }


        @putstr = (^str) {
            let i = 0 in {
                while *(^str + i) {
                    putchar(*(^str + i))
                    &i <- i + 1
                }
            }
        }
        "#;

        let ir_program = IRProgram::new(code);
        let p = ir_program.compile(10000);
        let layout = p.layout();
        let mut subleq_program = p.assemble(&layout);
        layout.annotate(&subleq_program, &mut std::io::stdout());

        interpret(&mut subleq_program, &mut std::io::stdin(), &mut std::io::stdout())
            .expect("uh oh");
    }
}