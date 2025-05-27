use std::{io};
use std::io::{Read, stdin, stdout, Write};
use std::str::{SplitWhitespace};
use std::time::Duration;
use crossterm::cursor::position;
use crossterm::cursor::Hide;
use crossterm::cursor::MoveTo;
use crossterm::cursor::Show;
use crossterm::cursor::MoveLeft;
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind};
use crossterm::{cursor, event, execute};
use crossterm::style::{Attribute, Color};
use crossterm::style::SetForegroundColor;
use crossterm::style::ResetColor;
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use crossterm::terminal::DisableLineWrap;
use trie::{Trie, TrieIterator};
use crate::history::{ForwardBackwardIterator, History, HistoryIterator};
use crate::suggestions::TokenSuggestions;
use crate::yesql_server::engine::data::{Data};
use prettytable::{Table, Row, Cell, Attr, color};
use prettytable::format::Alignment;

const COMMAND_COLOR: Color = (Color::Magenta);
const TEXT_COLOR: Color = (Color::Blue);
const SUGGESTION_COLOR: Color = (Color::White);
const PROMPT_COLOR: Color = (Color::Green);

/// Holds information about terminal window and current input prompt
pub struct Console {
    width: usize,
    height: usize,
    stdout: Box<dyn Write>,
    current_suggestion: String,
    input: String,
    tokens: Vec<usize>,
    error_state: bool,
    start_x: u16,
    start_y: u16,
}

impl Default for Console {
    /// Constructs an instance of Console
    fn default() -> Self {
        let (width, height) = terminal_size::terminal_size().expect("Invalid terminal configuration");
        ////enable_raw_mode().unwrap();
        ////execute!(stdout(), DisableLineWrap).unwrap();
        let (x, y) = position().expect("Cannot detect cursor position");
        Console {
            width: width.0 as usize,
            height: height.0 as usize,
            stdout: Box::new(io::stdout()),
            current_suggestion: String::new(),
            input: String::new(),
            tokens: Vec::new(),
            error_state: false,
            start_x: x,
            start_y: y,
        }
    }
}

impl Read for Console {
    /// Reads from console into a buffer
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        ////enable_raw_mode()?;
        ////execute!(stdout(), DisableLineWrap)?;
        let mut stdin = stdin();
        stdin.read(buf)
    }
}

impl Write for Console {
    /// Writes to console from a buffer
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        enable_raw_mode()?;
        execute!(stdout(), DisableLineWrap)?;
        self.stdout.write(buf)?;
        disable_raw_mode()?;
        Ok(buf.len())
    }

    /// Transmits all bytes of, and clears the STDOUT buffer of the current process
    fn flush(&mut self) -> io::Result<()> {
        self.stdout.flush()
    }
}

impl Console {
    /// Constructs an instance of Console
    pub fn new() -> Console {
        Self::default()
    }

    /// Enter TTY cooked mode
    /// - line buffering
    /// - user input is echoed to the terminal during typing
    /// - input is canonicalized - input string is returned after user hits enter key
    /// - output is canonicalized - linefeed character moves cursor to start of next line
    pub fn into_dumb_mode(&mut self) {
        //print!("{}", color::Fg(color::Reset));
        execute!(self.stdout, ResetColor).unwrap();
        self.flush();
        self.stdout = Box::new(stdout());
    }

    /// Enter TTY raw mode
    /// - no line buffering
    /// - user input is not echoed to the terminal during typing, it is up to the app to show characters being typed
    /// - input is not canonicalized - user input is instantaneously made available to the app keystroke by keystroke for processing
    /// - output is not canonicalized - linefeed character moves cursor one cell down, carriage return character moves cursor [X] cells left
    pub fn into_smart_mode(&mut self) {
        ////enable_raw_mode().unwrap();
        ////execute!(stdout(), DisableLineWrap).unwrap();
        self.stdout = Box::new(stdout());
    }

    pub fn prompt(&mut self, text: &str) {
        self.into_dumb_mode();
        print!("{}", SetForegroundColor(PROMPT_COLOR));
        print!("{}", text);
        self.into_smart_mode();
    }

    /// Clears currently displayed input suggestion
    fn clear_suggestion(&mut self) {
        let (x, mut y) = cursor::position().expect("Terminal error");
        let mut clearstring = String::new();
        for _ in 0..=self.current_suggestion.len() {
            clearstring += " ";
        }
        //print!("{}{}", cursor::Hide, SUGGESTION_COLOR);
        execute!(stdout(), Hide).unwrap();
        execute!(stdout(), SetForegroundColor(SUGGESTION_COLOR)).unwrap();
        y -= self.write(clearstring.as_str()) as u16;
        //print!("{}{}{}", cursor::Goto(x, y), TEXT_COLOR, cursor::Show);
        execute!(stdout(), MoveTo(x, y)).unwrap();
        execute!(stdout(), SetForegroundColor(TEXT_COLOR)).unwrap();
        execute!(stdout(), Show).unwrap();

        self.current_suggestion = String::new();
        self.flush();
    }

    /// Replaces currently displayed input suggestion with another string
    fn change_suggestion(&mut self, suggestion: &str) {
        self.clear_suggestion();
        self.current_suggestion = suggestion.to_string();
        self.display_suggestion();
    }

    /// Displays currently selected suggestion in front of the input cursor
    fn display_suggestion(&mut self) {
        let (x, mut y) = cursor::position().expect("Terminal error");
        //print!("{}{}", cursor::Hide, SUGGESTION_COLOR);
        execute!(stdout(), Hide).unwrap();
        execute!(stdout(), SetForegroundColor(SUGGESTION_COLOR)).unwrap();
        y -= self.write(self.current_suggestion.clone().as_str()) as u16;
        //print!("{}{}{}", cursor::Goto(x, y), TEXT_COLOR, cursor::Show);
        execute!(stdout(), MoveTo(x, y)).unwrap();
        //execute!(stdout(), MoveTo(x + 4, y)).unwrap();
        execute!(stdout(), SetForegroundColor(TEXT_COLOR)).unwrap();
        execute!(stdout(), Show).unwrap();
        self.flush();
    }

    /// Retrieves the index-th space delimited part of current input
    fn token(&self, index: usize) -> &str {
        &self.input[self.tokens[index]..]
    }

    /// Retrieves the last space delimited part of current input
    fn last_token(&self) -> &str {
        self.token(self.tokens.len() - 1)
    }

    /// Retrieves the first space delimited part of current input
    fn command_token(&self) -> &str {
        self.token(0)
    }

    /// Returns space delimited parts of current input
    fn tokens(&self) -> SplitWhitespace {
        self.input.split_whitespace()
    }

    /// Finds indexes of space delimited substrings of actual input - used for showing command name in different color than rest
    fn tokenize(&mut self) {
        self.tokens.clear();
        self.tokens.push(0);
        for (i, ch) in self.input.bytes().enumerate() {
            if ch == b' ' {
                self.tokens.push(i + 1);
            }
        }
    }

    /// Retrieves the suggestions trie for current input, based on tokens
    fn get_suggestions_trie(&self, root: &TokenSuggestions) -> Option<Trie<Box<TokenSuggestions>>> {
        let mut trie = root;
        for (i, token) in self.tokens().enumerate() {
            if i == self.tokens.len() - 1 {
                break;
            }
            if let Some(node) = trie.words().find(token) {
                trie = node.as_ref();
            } else {
                return None;
            }
        }
        trie.suggestion_trie().subtrie(self.last_token()).cloned()
    }

    /// Returns iterator over elements of the current suggestions trie
    fn get_suggestions_iterator<'a>(&self, trie: Option<&'a Trie<Box<TokenSuggestions>>>) -> Option<TrieIterator<'a, Box<TokenSuggestions>>> {
        if let Some(trie) = trie {
            Some(trie.iter())
        } else {
            None
        }
    }

    /// Selects and displays next suggestion, wraps around if all suggestions traversed
    fn advance_suggestion<'a>(&mut self, root: &'a TokenSuggestions, trie: &'a Option<Trie<Box<TokenSuggestions>>>, iterator: &mut Option<TrieIterator<'a, Box<TokenSuggestions>>>) {
        let trie = if let Some(trie) = trie {
            trie
        } else {
            self.clear_suggestion();
            return;
        };
        if let Some(suggestions_iter) = iterator {
            let mut next = suggestions_iter.next();
            if let None = next {
                *suggestions_iter = self.get_suggestions_iterator(Some(trie)).unwrap();
                next = suggestions_iter.next();
                if let None = next {
                    self.change_suggestion("");
                    return;
                }
            }
            self.change_suggestion(next.unwrap().0.clone().as_str());
        } else {
            self.change_suggestion("");
        }
    }

    /// Shows the previous command in history as suggestion
    fn advance_history<'a>(&mut self, iterator: &mut HistoryIterator<'a>) {
        let line = iterator.prev().map_or(String::new(), |str| str.to_string());
        self.change_suggestion(line.as_str());
    }

    /// Shows the next command in hostory as suggestion
    fn devance_history<'a>(&mut self, iterator: &mut HistoryIterator<'a>) {
        let line = iterator.next().map_or(String::new(), |str| str.to_string());
        self.change_suggestion(line.as_str());
    }

    /// Completes the current suggestion
    fn autocomplete(&mut self) {
        let suggestion = self.current_suggestion.clone();
        let is_command_colored = self.tokens.len() == 1 && !suggestion.starts_with(" ");
        self.input += suggestion.as_str();
        self.tokenize();
        if suggestion.starts_with(" ") {
            self.write(" ");
        }
        for (i, word) in suggestion.split_whitespace().enumerate() {
            if i == 0 && is_command_colored {
                print!("{}", SetForegroundColor(COMMAND_COLOR));
            } else {
                print!("{}", SetForegroundColor(TEXT_COLOR));
            }
            if i > 0 {
                self.write(" ");
            }
            self.write(word);
            if i == 0 {
                print!("{}", SetForegroundColor(TEXT_COLOR));
            }
        }
        stdout().flush().unwrap();

        /// Get terminal size and cursor position
        let (width, _) = terminal_size::terminal_size().unwrap();

        if let Ok((mut x, mut y)) = cursor::position() {
            let visual_len = (self.start_x + self.input.len() as u16) % width.0;
            let lines = self.start_y + (self.start_x + self.input.len() as u16) as u16 / width.0;
            y += lines;
            x = visual_len;

            /// Move cursor to calculated position
            execute!(stdout(), MoveTo(x, y)).unwrap();
            }
        self.change_suggestion("");
    }
    /// Completes the current suggestion


    /// Writes a string to the screen, correctly handling line wraparound
    pub fn write(&mut self, text: &str) -> usize {
        //let (x, mut y) = cursor::position().expect("Terminal error");
        //execute!(stdout(), MoveTo(x + 2, y)).unwrap();
        let mut new_lines = 0;
        let (width, height) = terminal_size::terminal_size().unwrap();
        for character in text.chars() {
            if let Ok((xprev, yprev)) = cursor::position() {
                if character == '\n' {
                    print!("\r");
                }
                print!("{}", character);
                stdout().flush().unwrap();

                if let Ok((xnow, ynow)) = cursor::position() {
                    if xnow > width.0 || (xnow == xprev && xnow == width.0) {
                        print!("\r\n");
                        stdout().flush().unwrap();

                        let ynow = cursor::position().unwrap().1;
                        if yprev == height.0 as u16 && ynow == height.0 as u16 {
                            new_lines += 1;
                        }
                    }
                }
            }
        }
        return new_lines;
    }

    /// Erases last character of input, clears corresponding cell and moves cursor to it
    fn backspace(&mut self) {
        let (width, height) = terminal_size::terminal_size().unwrap();
        let (x, y) = cursor::position().unwrap();
        if x == 1 {
            //print!("{} {}", cursor::Goto(width.0, y - 1), cursor::Goto(width.0, y - 1));
            execute!(stdout(), MoveTo(width.0, y - 1)).unwrap();
            execute!(stdout(), MoveTo(width.0, y - 1)).unwrap();
        } else {
            //print!("{}", cursor::Left(1));
            execute!(stdout(), MoveLeft(1)).unwrap();
            self.write(" ");
            //print!("{}", cursor::Left(1));
            execute!(stdout(), MoveLeft(1)).unwrap();
        }
    }

    /// Reads an input line from user and realizes autosuggestions using the provided suggestions trie and history trie
    pub fn command_line(&mut self, root_suggestions: TokenSuggestions, history: &mut History) -> String {

        self.input = String::new();
        self.tokens = vec![0];

        let mut root_suggestions = root_suggestions;
        root_suggestions.merge(history.as_suggestions_trie());

        let mut suggestions_trie = self.get_suggestions_trie(&root_suggestions);
        let mut suggestions_iter = self.get_suggestions_iterator(suggestions_trie.as_ref());

        let mut history_trie = None;
        let mut history_iter = None;

        let (x, y) = position().expect("Cannot detect cursor position");
        self.start_x = x;
        self.start_y = y;

        print!("{}", SetForegroundColor(COMMAND_COLOR));
        let mut end_line = false;
        enable_raw_mode().unwrap();

        //for key in io::stdin().keys() {
        loop{
            if event::poll(Duration::from_millis(500)).unwrap() {
                if (self.tokens.len() <= 1) {
                    print!("{}", SetForegroundColor(COMMAND_COLOR));
                } else {
                    print!("{}", SetForegroundColor(TEXT_COLOR));
                }
                if let Event::Key(KeyEvent{code, kind, ..}) = event::read().unwrap() {
                    if kind == KeyEventKind::Press {
                        match code {
                            KeyCode::Backspace => {
                                if self.input.len() > 0 {
                                    if self.input.as_bytes()[self.input.len() - 1] == b' ' {
                                        self.tokens.pop();
                                    }
                                    self.input.remove(self.input.len() - 1);
                                    self.backspace();

                                    drop(suggestions_iter);
                                    suggestions_trie = self.get_suggestions_trie(&root_suggestions);
                                    suggestions_iter = self.get_suggestions_iterator(suggestions_trie.as_ref());

                                    history_iter = None;
                                    history_trie = None;

                                    self.advance_suggestion(&root_suggestions, &suggestions_trie, &mut suggestions_iter);
                                }
                            }
                            KeyCode::Right => {
                                self.advance_suggestion(&root_suggestions, &suggestions_trie, &mut suggestions_iter);
                            }
                            KeyCode::Left => {
                                if let Ok((x, y)) = cursor::position() {
                                    if x > 0 {
                                        execute!(stdout(), MoveLeft(1)).unwrap();
                                    }
                                }
                            }
                            KeyCode::Up => {
                                if history_trie.is_none() {
                                    history_trie = Some(history.subtrie_slice(self.input.as_str()));
                                    history_iter = Some(history_trie.as_ref().unwrap().iter());
                                }
                                self.advance_history(history_iter.as_mut().unwrap());
                            }
                            KeyCode::Down => {
                                if history_trie.is_none() {
                                    history_trie = Some(history.subtrie_slice(self.input.as_str()));
                                    history_iter = Some(history_trie.as_ref().unwrap().iter());
                                }
                                self.devance_history(history_iter.as_mut().unwrap());
                            }
                            KeyCode::Tab => {
                                self.autocomplete();

                                history_iter = None;
                                history_trie = None;
                            }
                            KeyCode::Enter => {
                                self.clear_suggestion();
                                self.write("\r\n");
                                end_line = true;
                            }
                            KeyCode::Char(ch) => {
                                // if ch == '\n' {
                                //     self.clear_suggestion();
                                //     self.write("\r\n");
                                //     break;
                                // }
                                self.write(ch.to_string().as_str());
                                self.flush();
                                match ch {
                                    ' ' => {
                                        self.tokens.push(self.input.len() + 1);
                                        self.input += ch.to_string().as_str();
                                    }
                                    _ => {
                                        self.input += ch.to_string().as_str();
                                    }
                                }

                                drop(suggestions_iter);
                                suggestions_trie = self.get_suggestions_trie(&root_suggestions);
                                suggestions_iter = self.get_suggestions_iterator(suggestions_trie.as_ref());

                                history_iter = None;
                                history_trie = None;

                                self.advance_suggestion(&root_suggestions, &suggestions_trie, &mut suggestions_iter);
                            }
                            _ => {}
                        };
                    }

                    if end_line {
                        break;
                    }


                }

            }
        }
        history.push(self.input.as_str());
        execute!(self.stdout, ResetColor).unwrap();
        disable_raw_mode().unwrap();
        self.flush();
        self.input.clone()
    }

}
pub fn print_data_as_table(data: Data) {
    /// If the data is a List with Some rows
    if let Data::List(Some(rows)) = data {
        if rows.is_empty() {
            println!("(no rows)");
            return;
        }

        let mut table = Table::new();

        /// Iterate over each row in the list
        for row in rows.iter() {
            if let Data::List(Some(inner_list)) = row {
                let mut cells = vec![];

                /// Iterate over each element in the inner list (row's columns)
                for item in inner_list.iter() {
                    match item {
                        Data::Integer(Some(i)) => cells.push(Cell::new(&i.to_string())),
                        Data::String(Some(s)) => cells.push(Cell::new(&s)),
                        Data::Float(Some(f)) => cells.push(Cell::new(&f.to_string())),
                        Data::Logical(Some(l)) => cells.push(Cell::new(&l.to_string())),
                        Data::DateTime(Some(d)) => cells.push(Cell::new(&d.to_string())),
                        Data::Signature(Some(s)) => cells.push(Cell::new_align(&s.name.to_string(), Alignment::CENTER).with_style(Attr::ForegroundColor(color::BRIGHT_MAGENTA))),
                        _ => cells.push(Cell::new("")), // For any other types, just add an empty cell
                    }
                }
                table.add_row(Row::new(cells));
            }
        }
        table.printstd();
    } else {
        println!("Unexpected data format: {:#?}", data);
    }
}
