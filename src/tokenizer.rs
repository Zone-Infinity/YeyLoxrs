//! Scanner / Tokenizer for the Lox language.
//!
//! Notes:
//! - `ScanMode::Lexeme` emits `Token::TestNumber(String, f64)` for numeric literals so unit tests can assert the exact lexeme. In production use `ScanMode::Value` to get `Token::Number(f64)`.

use crate::error::ExitCode;
use std::fmt;
use std::iter::Peekable;
use std::str::Chars;

/// How number literals are emitted while scanning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanMode {
    /// Emit `Token::Number(f64)` (production use).
    Value,
    /// Emit `Token::TestNumber(lexeme, value)` so tests can assert the exact lexeme.
    Lexeme,
}

/// Tokens for the language.
///
/// `TestNumber(String, f64)` is emitted only when scanning with `ScanMode::Lexeme` (for unit tests where you want to assert the original lexeme).
#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Identifier(String),
    Boolean(bool),
    Number(f64),
    TestNumber(String, f64),
    String(String),
    Nil,

    // Arithmetic
    Minus,
    Plus,
    Star,
    Slash,

    // Relational
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    EqualEqual,
    BangEqual,

    // Logical
    Bang,
    And,
    Or,

    // Delimiters and Punctuation
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Comma,
    Dot,
    Semicolon,

    // Statements / Keywords
    Equal,
    Print,
    Var,
    If,
    Else,
    While,
    For,
    Fun,
    Return,
    Class,
    This,
    Super,

    // End of file
    // `EOF` is the book's token name (Crafting Interpreters), so it keeps its spelling.
    #[allow(clippy::upper_case_acronyms)]
    EOF,
}

/// A token together with its source line.
#[derive(Clone, Debug, PartialEq)]
pub struct LocatedToken {
    pub token: Token,
    pub line: usize,
}

impl fmt::Display for LocatedToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.token, f)
    }
}

impl Token {
    pub fn from_keyword(s: &str) -> Option<Self> {
        match s {
            "true" => Some(Token::Boolean(true)),
            "false" => Some(Token::Boolean(false)),
            "nil" => Some(Token::Nil),
            "print" => Some(Token::Print),
            "var" => Some(Token::Var),
            "if" => Some(Token::If),
            "else" => Some(Token::Else),
            "while" => Some(Token::While),
            "for" => Some(Token::For),
            "fun" => Some(Token::Fun),
            "return" => Some(Token::Return),
            "class" => Some(Token::Class),
            "this" => Some(Token::This),
            "super" => Some(Token::Super),
            "and" => Some(Token::And),
            "or" => Some(Token::Or),
            _ => None,
        }
    }

    /// Minimal printable version of this token (for parser/debug use).
    pub fn minimal(&self) -> String {
        use Token::*;
        match self {
            Boolean(b) => b.to_string(),
            Number(n) => n.to_string(),
            String(s) => s.clone(),
            Nil => "nil".into(),

            Minus => "-".into(),
            Plus => "+".into(),
            Star => "*".into(),
            Slash => "/".into(),

            EqualEqual => "==".into(),
            BangEqual => "!=".into(),
            Less => "<".into(),
            LessEqual => "<=".into(),
            Greater => ">".into(),
            GreaterEqual => ">=".into(),
            Equal => "=".into(),
            Bang => "!".into(),

            LeftParen => "(".into(),
            RightParen => ")".into(),
            LeftBrace => "{".into(),
            RightBrace => "}".into(),
            Comma => ",".into(),
            Dot => ".".into(),
            Semicolon => ";".into(),

            And => "and".into(),
            Or => "or".into(),
            If => "if".into(),
            Else => "else".into(),
            While => "while".into(),
            For => "for".into(),
            Fun => "fun".into(),
            Return => "return".into(),
            Var => "var".into(),
            Class => "class".into(),
            This => "this".into(),
            Super => "super".into(),
            Print => "print".into(),

            Identifier(name) => name.clone(),

            EOF => "EOF".into(),

            TestNumber(_, _) => {
                panic!("TestNumber should not be used outside testing")
            }
        }
    }
}

pub struct Scanner<'a> {
    chars: Peekable<Chars<'a>>,
    line: usize,
}

impl<'a> Scanner<'a> {
    pub fn new(src: &'a str) -> Self {
        Scanner {
            chars: src.chars().peekable(),
            line: 1,
        }
    }

    /// Main scanning entry. `mode` controls whether `TestNumber` tokens are emitted.
    pub fn scan_tokens(&mut self, mode: ScanMode) -> (Vec<LocatedToken>, ExitCode) {
        let mut tokens = Vec::new();
        let mut exit_code = ExitCode::Success;

        while let Some(&ch) = self.chars.peek() {
            match ch {
                // whitespace handling
                ' ' | '\t' | '\r' => {
                    self.chars.next();
                }
                '\n' => {
                    self.line += 1;
                    self.chars.next();
                }

                // identifiers & keywords
                'a'..='z' | 'A'..='Z' | '_' => {
                    let ident = self.read_identifier();
                    let token = Token::from_keyword(&ident).unwrap_or(Token::Identifier(ident));
                    tokens.push(LocatedToken {
                        token,
                        line: self.line,
                    });
                }

                // numbers
                '0'..='9' => {
                    let (lexeme, parsed) = self.read_number();
                    match parsed {
                        Ok(num) => {
                            if mode == ScanMode::Lexeme {
                                tokens.push(LocatedToken {
                                    token: Token::TestNumber(lexeme, num),
                                    line: self.line,
                                });
                            } else {
                                tokens.push(LocatedToken {
                                    token: Token::Number(num),
                                    line: self.line,
                                });
                            }
                        }
                        Err(e) => {
                            eprintln!("[line {}] Error: {}", self.line, e);
                            exit_code = ExitCode::SyntaxError;
                            // skip the bad number characters to avoid infinite loop
                        }
                    }
                }

                // strings
                '"' => {
                    self.chars.next(); // consume opening quote
                    match self.read_string() {
                        Ok(s) => tokens.push(LocatedToken {
                            token: Token::String(s),
                            line: self.line,
                        }),
                        Err(msg) => {
                            eprintln!("[line {}] Error: {}", self.line, msg);
                            exit_code = ExitCode::SyntaxError;
                        }
                    }
                }

                // single/double char tokens
                '(' => {
                    tokens.push(LocatedToken {
                        token: Token::LeftParen,
                        line: self.line,
                    });
                    self.chars.next();
                }
                ')' => {
                    tokens.push(LocatedToken {
                        token: Token::RightParen,
                        line: self.line,
                    });
                    self.chars.next();
                }
                '{' => {
                    tokens.push(LocatedToken {
                        token: Token::LeftBrace,
                        line: self.line,
                    });
                    self.chars.next();
                }
                '}' => {
                    tokens.push(LocatedToken {
                        token: Token::RightBrace,
                        line: self.line,
                    });
                    self.chars.next();
                }
                ',' => {
                    tokens.push(LocatedToken {
                        token: Token::Comma,
                        line: self.line,
                    });
                    self.chars.next();
                }
                '.' => {
                    tokens.push(LocatedToken {
                        token: Token::Dot,
                        line: self.line,
                    });
                    self.chars.next();
                }
                ';' => {
                    tokens.push(LocatedToken {
                        token: Token::Semicolon,
                        line: self.line,
                    });
                    self.chars.next();
                }
                '+' => {
                    tokens.push(LocatedToken {
                        token: Token::Plus,
                        line: self.line,
                    });
                    self.chars.next();
                }
                '-' => {
                    tokens.push(LocatedToken {
                        token: Token::Minus,
                        line: self.line,
                    });
                    self.chars.next();
                }
                '*' => {
                    tokens.push(LocatedToken {
                        token: Token::Star,
                        line: self.line,
                    });
                    self.chars.next();
                }

                // slash could be comment or operator
                '/' => {
                    self.chars.next(); // consume '/'
                    if let Some(&next) = self.chars.peek() {
                        if next == '/' {
                            // line comment: consume until newline (or EOF)
                            self.chars.next(); // consume second '/'
                            while !matches!(self.chars.peek(), Some(&'\n') | None) {
                                self.chars.next();
                            }
                        } else if next == '*' {
                            // block comment: consume '/*' ... '*/'
                            self.chars.next(); // consume '*'
                            if let Err(msg) = self.read_block_comment() {
                                eprintln!("[line {}] Error: {}", self.line, msg);
                                exit_code = ExitCode::SyntaxError;
                            }
                        } else {
                            tokens.push(LocatedToken {
                                token: Token::Slash,
                                line: self.line,
                            });
                        }
                    } else {
                        tokens.push(LocatedToken {
                            token: Token::Slash,
                            line: self.line,
                        });
                    }
                }

                // relational/equality/assignment operators: ! = < >
                '!' | '=' | '<' | '>' => {
                    let op = ch;
                    self.chars.next();
                    let is_eq = matches!(self.chars.peek(), Some('='));
                    if is_eq {
                        self.chars.next();
                    }
                    use Token::*;
                    let tok = match (op, is_eq) {
                        ('=', true) => EqualEqual,
                        ('=', false) => Equal,
                        ('!', true) => BangEqual,
                        ('!', false) => Bang,
                        ('<', true) => LessEqual,
                        ('<', false) => Less,
                        ('>', true) => GreaterEqual,
                        ('>', false) => Greater,
                        _ => unreachable!(),
                    };
                    tokens.push(LocatedToken {
                        token: tok,
                        line: self.line,
                    });
                }

                _ => {
                    eprintln!("[line {}] Error: Unexpected character: {}", self.line, ch);
                    exit_code = ExitCode::SyntaxError;
                    self.chars.next();
                }
            }
        }

        tokens.push(LocatedToken {
            token: Token::EOF,
            line: self.line,
        });
        (tokens, exit_code)
    }

    /// Read an identifier (or keyword) starting at the current position.
    fn read_identifier(&mut self) -> String {
        let mut buf = String::new();
        while let Some(&c) = self.chars.peek() {
            if c.is_ascii_alphanumeric() || c == '_' {
                buf.push(c);
                self.chars.next();
            } else {
                break;
            }
        }
        buf
    }

    /// Read a numeric literal and return (lexeme, parse_result).
    ///
    /// This supports integer and fractional numbers (e.g., 123, 123.45).
    /// It does not accept leading '.' numbers like `.5`.
    fn read_number(&mut self) -> (String, Result<f64, String>) {
        let mut buf = String::new();
        // integer part
        self.consume_digits(&mut buf);

        // fractional part
        if let Some(&'.') = self.chars.peek() {
            // peek next to ensure it's followed by a digit; otherwise treat '.' as a separate token.
            // save position by checking next-next char
            let mut clone_iter = self.chars.clone();
            clone_iter.next(); // consume '.'
            if let Some(&next_ch) = clone_iter.peek() {
                if next_ch.is_ascii_digit() {
                    // consume '.' and fraction
                    buf.push('.');
                    self.chars.next(); // consume '.'
                    self.consume_digits(&mut buf);
                }
            }
        }

        match buf.parse::<f64>() {
            Ok(n) => (buf, Ok(n)),
            Err(_) => (
                buf.clone(),
                Err(format!("Invalid number literal '{}'", buf)),
            ),
        }
    }

    fn consume_digits(&mut self, buf: &mut String) {
        while let Some(&c) = self.chars.peek() {
            if c.is_ascii_digit() {
                buf.push(c);
                self.chars.next();
            } else {
                break;
            }
        }
    }

    fn read_string(&mut self) -> Result<String, String> {
        let mut buf = String::new();
        for c in self.chars.by_ref() {
            if c == '"' {
                return Ok(buf);
            }
            if c == '\n' {
                self.line += 1;
            }
            buf.push(c);
        }
        Err("Unterminated string.".into())
    }

    /// Read a block comment `/* ... */`. Tracks newlines. Returns Err on unterminated.
    fn read_block_comment(&mut self) -> Result<(), String> {
        let mut prev = '\0';
        for c in self.chars.by_ref() {
            if prev == '*' && c == '/' {
                return Ok(());
            }
            if c == '\n' {
                self.line += 1;
            }
            prev = c;
        }
        Err("Unterminated block comment.".into())
    }
}

pub fn tokenize(src: &str, mode: ScanMode) -> (Vec<LocatedToken>, ExitCode) {
    let mut scanner = Scanner::new(src);
    scanner.scan_tokens(mode)
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Token::*;
        match self {
            Identifier(s) => write!(f, "IDENTIFIER {} null", s),
            String(s) => write!(f, "STRING \"{}\" {}", s, s),
            Number(n) => write!(f, "NUMBER {} {:?}", n, n),
            TestNumber(s, n) => write!(f, "NUMBER {} {:?}", s, n),
            Boolean(b) => write!(f, "{} {} null", b.to_string().to_uppercase(), b),
            Nil => write!(f, "NIL nil null"),

            Plus => write!(f, "PLUS + null"),
            Minus => write!(f, "MINUS - null"),
            Star => write!(f, "STAR * null"),
            Slash => write!(f, "SLASH / null"),

            EqualEqual => write!(f, "EQUAL_EQUAL == null"),
            BangEqual => write!(f, "BANG_EQUAL != null"),
            Less => write!(f, "LESS < null"),
            LessEqual => write!(f, "LESS_EQUAL <= null"),
            Greater => write!(f, "GREATER > null"),
            GreaterEqual => write!(f, "GREATER_EQUAL >= null"),
            Equal => write!(f, "EQUAL = null"),
            Bang => write!(f, "BANG ! null"),

            LeftParen => write!(f, "LEFT_PAREN ( null"),
            RightParen => write!(f, "RIGHT_PAREN ) null"),
            LeftBrace => write!(f, "LEFT_BRACE {{ null"),
            RightBrace => write!(f, "RIGHT_BRACE }} null"),
            Semicolon => write!(f, "SEMICOLON ; null"),
            Comma => write!(f, "COMMA , null"),
            Dot => write!(f, "DOT . null"),

            Print => write!(f, "PRINT print null"),
            Var => write!(f, "VAR var null"),
            If => write!(f, "IF if null"),
            Else => write!(f, "ELSE else null"),
            While => write!(f, "WHILE while null"),
            For => write!(f, "FOR for null"),
            Fun => write!(f, "FUN fun null"),
            Return => write!(f, "RETURN return null"),
            Class => write!(f, "CLASS class null"),
            This => write!(f, "THIS this null"),
            Super => write!(f, "SUPER super null"),
            And => write!(f, "AND and null"),
            Or => write!(f, "OR or null"),
            EOF => write!(f, "EOF  null"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(src: &str) -> (Vec<Token>, ExitCode) {
        {
            let (tokens, code) = tokenize(src, ScanMode::Value);
            (tokens.into_iter().map(|t| t.token).collect(), code)
        }
    }

    #[test]
    fn scans_keywords_identifiers_and_numbers() {
        let (tokens, code) = scan("var answer = 42;");
        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens,
            vec![
                Token::Var,
                Token::Identifier("answer".to_string()),
                Token::Equal,
                Token::Number(42.0),
                Token::Semicolon,
                Token::EOF,
            ]
        );
    }

    #[test]
    fn scans_string_bool_and_nil() {
        let (tokens, code) = scan("\"hi\" true false nil");
        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens,
            vec![
                Token::String("hi".to_string()),
                Token::Boolean(true),
                Token::Boolean(false),
                Token::Nil,
                Token::EOF,
            ]
        );
    }

    #[test]
    fn test_mode_keeps_the_number_lexeme() {
        let (tokens, _) = tokenize("123.45", ScanMode::Lexeme);
        let tokens: Vec<Token> = tokens.into_iter().map(|t| t.token).collect();
        assert_eq!(
            tokens,
            vec![Token::TestNumber("123.45".to_string(), 123.45), Token::EOF]
        );
        let (tokens, _) = scan("123.45");
        assert_eq!(tokens, vec![Token::Number(123.45), Token::EOF]);
    }

    #[test]
    fn scans_two_character_operators() {
        let (tokens, code) = scan("!= == <= >=");
        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens,
            vec![
                Token::BangEqual,
                Token::EqualEqual,
                Token::LessEqual,
                Token::GreaterEqual,
                Token::EOF,
            ]
        );
    }

    #[test]
    fn skips_line_and_block_comments() {
        let (tokens, code) = scan("// a note\n/* multi\nline */ 1");
        assert_eq!(code, ExitCode::Success);
        assert_eq!(tokens, vec![Token::Number(1.0), Token::EOF]);
    }

    #[test]
    fn dot_after_integer_without_fraction_is_a_dot_token() {
        // `read_number` only takes the `.` when a digit follows it.
        let (tokens, code) = scan("123.foo");
        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens,
            vec![
                Token::Number(123.0),
                Token::Dot,
                Token::Identifier("foo".to_string()),
                Token::EOF,
            ]
        );
    }

    #[test]
    fn unterminated_string_is_a_syntax_error() {
        // The scanner reports the error to stderr; only the code and the
        // tokens are asserted here.
        let (tokens, code) = scan("\"oops");
        assert_eq!(code, ExitCode::SyntaxError);
        assert_eq!(tokens, vec![Token::EOF]);
    }

    #[test]
    fn unexpected_character_is_a_syntax_error() {
        let (tokens, code) = scan("@");
        assert_eq!(code, ExitCode::SyntaxError);
        assert_eq!(tokens, vec![Token::EOF]);
    }

    #[test]
    fn unterminated_block_comment_is_a_syntax_error() {
        let (tokens, code) = scan("/* never closed");
        assert_eq!(code, ExitCode::SyntaxError);
        assert_eq!(tokens, vec![Token::EOF]);
    }

    #[test]
    fn token_display_matches_command_output() {
        assert_eq!(Token::Number(42.0).to_string(), "NUMBER 42 42.0");
        assert_eq!(Token::EOF.to_string(), "EOF  null");
        assert_eq!(
            Token::Identifier("x".to_string()).to_string(),
            "IDENTIFIER x null"
        );
        assert_eq!(Token::String("s".to_string()).to_string(), "STRING \"s\" s");
    }
}

#[cfg(test)]
mod line_tracking_tests {
    use super::*;

    #[test]
    fn tracks_lines_across_comments_and_blank_lines() {
        let (tokens, code) = tokenize(
            "var\n\n// comment\n/* block\ncomment */\nprint 42;\n",
            ScanMode::Value,
        );

        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens.iter().map(|t| t.line).collect::<Vec<_>>(),
            vec![1, 6, 6, 6, 7]
        );
    }

    #[test]
    fn multiline_string_uses_closing_line() {
        let (tokens, code) = tokenize("\"hello\nworld\";\n", ScanMode::Value);

        assert_eq!(code, ExitCode::Success);
        assert_eq!(
            tokens.iter().map(|t| t.line).collect::<Vec<_>>(),
            vec![2, 2, 3]
        );
    }
}
