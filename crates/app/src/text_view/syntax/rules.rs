//! Words and marks of the languages coloured without a grammar.
use super::{Class, Syntax};

#[derive(Clone, Copy)]
pub(super) struct Rules {
    pub line: &'static [&'static str],
    pub block: Option<(&'static str, &'static str)>,
    /// Marks that open a string. Without `'`, it only encloses one character.
    pub quotes: &'static str,
    /// No escapes between apostrophes.
    pub raw_quote: bool,
    pub triple: bool,
    /// Strings between grave accents, over several lines.
    pub tick: bool,
    /// `#word` at the beginning of a line.
    pub directive: bool,
    pub dollar: bool,
    /// Capitals tell types and constants from other names.
    pub names: bool,
    /// Capitals do not matter in words.
    fold: bool,
    words: &'static str,
    types: &'static str,
    constants: &'static str,
}
const BASE: Rules = Rules {
    line: &["//"],
    block: Some(("/*", "*/")),
    quotes: "\"",
    raw_quote: false,
    triple: false,
    tick: false,
    directive: false,
    dollar: false,
    names: true,
    fold: false,
    words: "",
    types: "",
    constants: "true false null",
};
const HASH: Rules = Rules {
    line: &["#"],
    block: None,
    quotes: "\"'",
    ..BASE
};

fn has(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|w| w == word)
}
impl Rules {
    pub fn class(&self, word: &str) -> Class {
        let lower;
        let word = if self.fold {
            lower = word.to_lowercase();
            &lower
        } else {
            word
        };
        if has(self.words, word) {
            Class::Keyword
        } else if has(self.types, word) {
            Class::Type
        } else if has(self.constants, word) {
            Class::Literal
        } else {
            Class::Name
        }
    }
}
pub(super) fn named(word: &str) -> Class {
    let mut letters = word.chars().filter(|c| c.is_alphabetic());
    let first = letters.next().is_some_and(char::is_uppercase);
    if !first {
        Class::Name
    } else if letters.clone().any(char::is_lowercase) {
        Class::Type
    } else if letters.next().is_some() {
        Class::Literal
    } else {
        // A single capital is usually a generic type.
        Class::Type
    }
}

const C: &str = "alignas alignof asm auto break case catch class co_await co_return co_yield concept const consteval constexpr constinit const_cast continue decltype default delete do dynamic_cast else enum explicit export extern final for friend goto if inline mutable namespace new noexcept operator override private protected public register reinterpret_cast requires restrict return sizeof static static_assert static_cast struct switch template throw try typedef typeid typename union using virtual volatile while";
const C_TYPES: &str = "bool char char8_t char16_t char32_t double float int long short signed unsigned void wchar_t size_t ssize_t ptrdiff_t intptr_t uintptr_t int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t id BOOL BYTE WORD DWORD vec2 vec3 vec4 mat2 mat3 mat4 sampler2D";
const JS: &str = "abstract any as async await break case catch class const continue debugger declare default delete do else enum export extends finally for from function get if implements import in infer instanceof interface keyof let namespace new of package private protected public readonly return satisfies set static super switch throw try type typeof var void while with yield";

pub(super) fn of(syntax: Syntax) -> Rules {
    use Syntax::*;
    match syntax {
        Pattern | Template => Rules {
            quotes: "\"'",
            directive: true,
            names: false,
            ..BASE
        },
        Cpp | ObjectiveC | Glsl => Rules {
            directive: true,
            words: if syntax == Glsl {
                "attribute break buffer case const continue default discard do else flat for highp if in inout layout lowp mediump out precision return shared smooth struct switch uniform varying while"
            } else {
                C
            },
            types: C_TYPES,
            constants: "true false nullptr NULL this self super nil YES NO",
            ..BASE
        },
        CSharp => Rules {
            directive: true,
            triple: true,
            words: "abstract as async await base break case catch checked class const continue default delegate do else enum event explicit extern finally fixed for foreach get goto if implicit in init interface internal is lock namespace new operator out override params partial private protected public readonly record ref required return sealed set sizeof stackalloc static struct switch throw try typeof unchecked unsafe using var virtual volatile when where while with yield",
            types: "bool byte char decimal double dynamic float int long nint nuint object sbyte short string uint ulong ushort void",
            constants: "true false null this",
            ..BASE
        },
        Java => Rules {
            triple: true,
            words: "abstract assert break case catch class continue default do else enum extends final finally for if implements import instanceof interface native new package permits private protected public record return sealed static strictfp switch synchronized throw throws transient try var volatile while yield",
            types: "boolean byte char double float int long short void",
            constants: "true false null this super",
            ..BASE
        },
        Kotlin | Scala => Rules {
            triple: true,
            words: "abstract actual annotation as break by case catch class companion constructor continue crossinline data def do else enum expect extends external final finally for forSome fun get given if implicit import in infix init inline inner interface internal is lateinit lazy match new noinline object open operator out override package private protected public reified return sealed set suspend tailrec then throw trait try type typealias val var vararg when where while with yield",
            constants: "true false null this super it",
            ..BASE
        },
        Swift => Rules {
            triple: true,
            words: "actor any as associatedtype async await break case catch class continue convenience default defer deinit do dynamic else enum extension fallthrough fileprivate final for func get guard if import in indirect infix init inout internal is lazy let mutating nonisolated open operator optional override postfix prefix private protocol public repeat required rethrows return set some static struct subscript switch throw throws try typealias unowned var weak where while",
            constants: "true false nil self Self super",
            ..BASE
        },
        Dart => Rules {
            quotes: "\"'",
            triple: true,
            words: "abstract as assert async await base break case catch class const continue covariant default deferred do dynamic else enum export extends extension external factory final finally for get hide if implements import in interface is late library mixin new of on operator part required rethrow return sealed set show static switch sync throw try typedef var when while with yield",
            types: "bool double int num void",
            constants: "true false null this super",
            ..BASE
        },
        D => Rules {
            tick: true,
            words: "abstract alias align asm assert auto break case cast catch class const continue debug default delegate delete deprecated do else enum export extern final finally for foreach foreach_reverse function goto if immutable import in inout interface invariant is lazy mixin module new nothrow out override package pragma private protected public pure ref return scope shared static struct switch synchronized template throw try typeid typeof union unittest version while with",
            types: "bool byte char dchar double float int long real short string ubyte uint ulong ushort void wchar",
            constants: "true false null this super",
            ..BASE
        },
        Go => Rules {
            tick: true,
            words: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var",
            types: "any bool byte comparable complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr",
            constants: "true false nil iota",
            ..BASE
        },
        Rust => Rules {
            words: "as async await break const continue crate dyn else enum extern fn for if impl in let loop macro_rules match mod move mut pub ref return static struct super trait type union unsafe use where while yield",
            types: "bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize",
            constants: "true false self Self",
            ..BASE
        },
        Zig => Rules {
            block: None,
            words: "addrspace align allowzero and anyframe anytype asm async await break callconv catch comptime const continue defer else enum errdefer error export extern fn for if inline linksection noalias noinline nosuspend opaque or orelse packed pub resume return struct suspend switch test threadlocal try union usingnamespace var volatile while",
            types: "anyerror bool f16 f32 f64 f128 i8 i16 i32 i64 i128 isize noreturn type u8 u16 u32 u64 u128 usize void",
            constants: "true false null undefined",
            ..BASE
        },
        Javascript | Typescript => Rules {
            quotes: "\"'",
            tick: true,
            words: JS,
            types: if syntax == Typescript {
                "bigint boolean never number object string symbol unknown"
            } else {
                ""
            },
            constants: "true false null undefined NaN Infinity this",
            ..BASE
        },
        Json | Json5 => Rules {
            line: if syntax == Json { &[] } else { &["//"] },
            block: (syntax == Json5).then_some(("/*", "*/")),
            quotes: if syntax == Json { "\"" } else { "\"'" },
            names: false,
            ..BASE
        },
        Php => Rules {
            line: &["//", "#"],
            quotes: "\"'",
            dollar: true,
            words: "abstract and as break callable case catch class clone const continue declare default do echo else elseif empty enum extends final finally fn for foreach function global goto if implements include include_once instanceof insteadof interface isset match namespace new or print private protected public readonly require require_once return static switch throw trait try unset use var while xor yield",
            types: "array bool float int iterable mixed never object string void",
            constants: "true false null self parent",
            ..BASE
        },
        Python => Rules {
            triple: true,
            words: "and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return try while with yield",
            types: "bool bytes complex dict float frozenset int list object set str tuple",
            constants: "True False None self cls",
            ..HASH
        },
        Ruby => Rules {
            words: "alias and attr_accessor attr_reader attr_writer begin break case class def defined do else elsif end ensure extend for if in include module next not or private protected public raise redo require require_relative rescue retry return then undef unless until when while yield",
            constants: "true false nil self super",
            ..HASH
        },
        Perl => Rules {
            dollar: true,
            words: "and cmp continue die do each else elsif eq for foreach ge gt if last le local lt my ne next no not or our package print redo require return sub unless until use while xor",
            ..HASH
        },
        Bash => Rules {
            raw_quote: true,
            dollar: true,
            names: false,
            words: "break case continue declare do done elif else esac eval exec exit export fi for function if in local readonly return select set shift source then trap typeset unset until while",
            types: "alias awk cat cd chmod cp cut echo find grep head kill ls mkdir mv printf pwd read rm sed sort sudo tail tar test touch tr xargs",
            constants: "true false",
            ..HASH
        },
        Powershell => Rules {
            block: Some(("<#", "#>")),
            raw_quote: true,
            dollar: true,
            fold: true,
            names: false,
            words: "begin break catch class continue data do dynamicparam else elseif end enum exit filter finally for foreach from function if in param process return switch throw trap try until using while",
            ..HASH
        },
        Make => Rules {
            quotes: "",
            dollar: true,
            names: false,
            words: "define else endef endif export ifdef ifeq ifndef ifneq include override undefine unexport vpath",
            ..HASH
        },
        R => Rules {
            words: "break else for function if in next repeat return while library require",
            constants: "TRUE FALSE NULL NA NaN Inf",
            names: false,
            ..HASH
        },
        Julia => Rules {
            block: Some(("#=", "=#")),
            quotes: "\"",
            triple: true,
            words: "abstract baremodule begin break catch const continue do else elseif end export finally for function global if import in let local macro module mutable primitive quote return struct try type using where while",
            constants: "true false nothing missing",
            ..HASH
        },
        Elixir => Rules {
            quotes: "\"",
            triple: true,
            words: "after alias and case catch cond def defimpl defmacro defmodule defp defprotocol defstruct do else end fn for if import in not or quote raise receive require rescue try unless unquote use when with",
            constants: "true false nil",
            ..HASH
        },
        Yaml => HASH,
        Lua => Rules {
            line: &["--"],
            block: Some(("--[[", "]]")),
            quotes: "\"'",
            names: false,
            words: "and break do else elseif end for function goto if in local not or repeat return then until while",
            constants: "true false nil self",
            ..BASE
        },
        Haskell => Rules {
            line: &["--"],
            block: Some(("{-", "-}")),
            words: "as case class data default deriving do else family forall foreign hiding if import in infix infixl infixr instance let module newtype of qualified then type where",
            constants: "",
            ..BASE
        },
        Ocaml => Rules {
            line: &[],
            block: Some(("(*", "*)")),
            words: "and as assert begin class constraint do done downto else end exception external for fun function functor if in include inherit initializer lazy let match method module mutable new nonrec object of open or private rec sig struct then to try type val virtual when while with",
            types: "array bool bytes char exn float int list option string unit",
            constants: "true false",
            ..BASE
        },
        Pascal => Rules {
            block: Some(("{", "}")),
            quotes: "'",
            raw_quote: true,
            fold: true,
            names: false,
            words: "and array as begin case class const constructor destructor div do downto else end except exports file finalization finally for function goto if implementation in inherited initialization inline interface is label library mod not object of on operator or out override packed private procedure program property protected public published raise record repeat set shl shr then to try type unit until uses var virtual while with xor",
            types: "ansistring boolean byte cardinal char double extended int64 integer longint longword pointer real shortint single smallint string word",
            constants: "true false nil self",
            ..BASE
        },
        Ada => Rules {
            line: &["--"],
            block: None,
            fold: true,
            names: false,
            words: "abort abs abstract accept access aliased all and array at begin body case constant declare delay delta digits do else elsif end entry exception exit for function generic goto if in interface is limited loop mod new not null of or others out overriding package pragma private procedure protected raise range record rem renames requeue return reverse select separate some subtype synchronized tagged task terminate then type until use when while with xor",
            types: "boolean character duration float integer natural positive string",
            constants: "true false",
            ..BASE
        },
        Fortran => Rules {
            line: &["!"],
            block: None,
            quotes: "\"'",
            fold: true,
            names: false,
            words: "allocatable allocate assign associate block call case close common contains continue cycle data deallocate dimension do else elseif end enddo endif entry equivalence exit external format function goto if implicit in include inout inquire intent interface intrinsic module namelist none nullify only open optional out parameter pointer print private procedure program public pure read recursive result return save select stop subroutine target then type use where while write",
            types: "character complex double integer logical precision real",
            constants: "",
            ..BASE
        },
        Sql => Rules {
            line: &["--"],
            quotes: "\"'",
            raw_quote: true,
            fold: true,
            names: false,
            words: "add all alter and as asc begin between by cascade case check column commit constraint create cross database default delete desc distinct drop else end except exists foreign from full function grant group having if in index inner insert intersect into is join key left like limit not offset on or order outer over partition primary procedure references replace returning revoke right rollback select set table then transaction trigger truncate union unique update using values view when where with",
            types: "bigint blob boolean bytea char date datetime decimal double float int integer json numeric real serial smallint text time timestamp tinyint uuid varchar",
            constants: "true false null",
            ..BASE
        },
        Matlab => Rules {
            line: &["%"],
            block: Some(("%{", "%}")),
            names: false,
            words: "break case catch classdef continue else elseif end enumeration events for function global if methods otherwise parfor persistent properties return spmd switch try while",
            constants: "true false pi inf nan eps",
            ..BASE
        },
        Latex => Rules {
            line: &["%"],
            block: None,
            quotes: "",
            names: false,
            constants: "",
            ..BASE
        },
        Lisp | Scheme | Description => Rules {
            line: &[";"],
            block: (syntax != Description).then_some(("#|", "|#")),
            names: false,
            words: "and begin case cond defclass define defmacro defmethod defparameter defun defvar do else flet if labels lambda let letrec loop or progn quote return setf setq unless when",
            constants: "nil t",
            ..BASE
        },
        Asm => Rules {
            line: &[";", "//"],
            quotes: "\"'",
            directive: true,
            fold: true,
            names: false,
            words: "adc add and call cmp dec div idiv imul inc int ja jae jb jbe je jg jge jl jle jmp jne jnz jz lea leave loop mov movsx movzx mul neg nop not or pop push ret rol ror sal sar sbb shl shr sub syscall test xor xchg bits db dd dq dw equ extern global org resb resd resq resw section times",
            types: "al ah ax eax rax bl bh bx ebx rbx cl ch cx ecx rcx dl dh dx edx rdx si esi rsi di edi rdi bp ebp rbp sp esp rsp r8 r9 r10 r11 r12 r13 r14 r15 byte word dword qword ptr",
            constants: "",
            ..BASE
        },
        Llvm => Rules {
            line: &[";"],
            block: None,
            names: false,
            words: "add align alloca and attributes bitcast br call constant declare define eq extractvalue fadd fcmp fdiv fmul fsub getelementptr global icmp inbounds insertvalue inttoptr invoke label load mul ne nsw nuw or phi private ptrtoint ret sdiv select sext shl store sub switch target to trunc type udiv unreachable xor zext",
            types: "double float half i1 i8 i16 i32 i64 i128 ptr void",
            ..BASE
        },
        Plain | Markdown | Html | Xml | Css => BASE,
    }
}
