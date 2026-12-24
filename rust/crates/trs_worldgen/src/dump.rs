//! Reads vanilla's state files (csharp/worldgen/WorldGenDump.cs, made by tools/worldgen-dump.sh): the whole state after each pass, stored as
//! what changed since the pass before.

use crate::tile::TileData;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A C# value. Plain values keep their bits: floats as `to_bits`, signed integers sign-extended.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Plain(u8, u64),
    Str(String),
    /// A reference to `State::object(id)`.
    Object(i32),
    Struct(Vec<(String, Value)>),
    /// An object the dump does not open; only its class name.
    Other(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Object {
    Class(String, Vec<(String, Value)>),
    Array(Vec<i32>, Vec<Value>),
    List(Vec<Value>),
    Set(Vec<Value>),
    Queue(Vec<Value>),
    Map(Vec<(Value, Value)>),
}

struct Cur<'a>(&'a [u8]);

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        assert!(n <= self.0.len(), "the state file ends too early");
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take(2).try_into().unwrap())
    }
    fn i32(&mut self) -> i32 {
        i32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn str(&mut self) -> String {
        let n = self.i32() as usize;
        String::from_utf8(self.take(n).to_vec()).expect("utf-8")
    }
    fn plain(&mut self, tag: u8) -> u64 {
        match tag {
            1 | 2 => self.u8() as u64,
            3 => self.u8() as i8 as i64 as u64,
            4 => self.u16() as i16 as i64 as u64,
            5 | 12 => self.u16() as u64,
            6 => self.i32() as i64 as u64,
            7 | 10 => self.i32() as u32 as u64,
            8 | 9 | 11 => u64::from_le_bytes(self.take(8).try_into().unwrap()),
            _ => panic!("value tag {tag}"),
        }
    }
    fn value(&mut self) -> Value {
        match self.u8() {
            0 => Value::Null,
            13 => Value::Str(self.str()),
            14 => Value::Object(self.i32()),
            15 => {
                self.str();
                Value::Struct(self.fields())
            }
            16 => Value::Other(self.str()),
            tag => Value::Plain(tag, self.plain(tag)),
        }
    }
    fn fields(&mut self) -> Vec<(String, Value)> {
        (0..self.i32()).map(|_| (self.str(), self.value())).collect()
    }
    fn object(&mut self) -> Object {
        match self.u8() {
            1 => Object::Class(self.str(), self.fields()),
            2 => {
                let tag = self.u8();
                let dims: Vec<i32> = (0..self.i32()).map(|_| self.i32()).collect();
                let n = dims.iter().map(|&d| d as usize).product();
                Object::Array(dims, (0..n).map(|_| if tag == 0 { self.value() } else { Value::Plain(tag, self.plain(tag)) }).collect())
            }
            3 => Object::List((0..self.i32()).map(|_| self.value()).collect()),
            4 => Object::Set((0..self.i32()).map(|_| self.value()).collect()),
            5 => Object::Map((0..self.i32()).map(|_| (self.value(), self.value())).collect()),
            6 => Object::Queue((0..self.i32()).map(|_| self.value()).collect()),
            k => panic!("object kind {k}"),
        }
    }
}

/// What one pass changed outside the tiles.
#[derive(Default)]
pub struct Changes {
    pub statics: Vec<String>,
    /// The changed objects with their contents before the pass (none: the object is new).
    pub objects: Vec<(i32, Option<Rc<Vec<u8>>>)>,
    pub tiles: usize,
}

pub struct State {
    dir: PathBuf,
    /// The number of the state file read last: 0 = before the first pass.
    pub index: usize,
    /// The pass that ended in this state.
    pub pass: String,
    statics: HashMap<String, Vec<u8>>,
    objects: HashMap<i32, Rc<Vec<u8>>>,
    pub width: i32,
    pub height: i32,
    pub tiles: Vec<TileData>,
}

impl State {
    /// The state before the first pass.
    pub fn open(dir: &Path) -> std::io::Result<State> {
        let mut s = State { dir: dir.into(), index: 0, pass: String::new(), statics: HashMap::new(), objects: HashMap::new(), width: 0, height: 0, tiles: Vec::new() };
        s.read(0)?;
        Ok(s)
    }

    /// Goes on to the state after the next pass.
    pub fn advance(&mut self) -> std::io::Result<Changes> {
        self.read(self.index + 1)
    }

    fn read(&mut self, index: usize) -> std::io::Result<Changes> {
        let data = std::fs::read(self.dir.join(format!("state_{index:03}.bin")))?;
        let mut c = Cur(&data);
        assert_eq!(c.take(8), b"TRSWGEN1", "not a world generation state file");
        self.index = index;
        self.pass = c.str();
        let mut out = Changes::default();
        for _ in 0..c.i32() {
            let name = c.str();
            let n = c.i32() as usize;
            self.statics.insert(name.clone(), c.take(n).to_vec());
            out.statics.push(name);
        }
        for _ in 0..c.i32() {
            let id = c.i32();
            let n = c.i32() as usize;
            let old = self.objects.insert(id, Rc::new(c.take(n).to_vec()));
            out.objects.push((id, old));
        }
        (self.width, self.height) = (c.i32(), c.i32());
        self.tiles.resize(self.width as usize * self.height as usize, TileData::default());
        for _ in 0..c.i32() {
            let x = c.i32() as usize;
            let n = c.i32() as usize;
            let mut r = Cur(c.take(n));
            let mut p = x * self.height as usize;
            while !r.0.is_empty() {
                let run = r.u16() as usize;
                let t = TileData { type_: r.u16(), wall: r.u16(), liquid: r.u8(), header: r.u16(), b1: r.u8(), b2: r.u8(), b3: r.u8(), frame_x: r.u16() as i16, frame_y: r.u16() as i16 };
                for q in &mut self.tiles[p..p + run] {
                    out.tiles += (*q != t) as usize;
                    *q = t;
                }
                p += run;
            }
            assert_eq!(p, (x + 1) * self.height as usize, "column {x} is not whole");
        }
        assert!(c.0.is_empty(), "bytes left over in state {index}");
        Ok(out)
    }

    pub fn static_field(&self, name: &str) -> Option<Value> {
        self.statics.get(name).map(|b| Cur(b).value())
    }
    pub fn object(&self, id: i32) -> Object {
        Self::decode(&self.objects[&id])
    }
    pub fn decode(b: &[u8]) -> Object {
        Cur(b).object()
    }
    /// A static `bool[]`.
    pub fn bools(&self, name: &str) -> Vec<bool> {
        let Some(Value::Object(id)) = self.static_field(name) else { panic!("{name} is not an array") };
        let Object::Array(_, v) = self.object(id) else { panic!("{name} is not an array") };
        v.iter().map(|v| matches!(v, Value::Plain(1, 1))).collect()
    }
    /// `HashWorld` of this state's tiles.
    pub fn hash(&self) -> u32 {
        crate::tile::hash_world(self.tiles.chunks(self.height as usize).map(|c| c.to_vec()), &self.bools("Terraria.Main.tileFrameImportant"), &self.bools("Terraria.ID.TileID+Sets.SaveSlopes"))
    }
}
