// src/resolver.rs
use crate::ast::{Expr, Stmt};
use crate::debug;
use crate::debug_guard::DEBUG_MODE;
use crate::error::ParseError;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
enum FunctionType {
    None,
    Function,
    Method,
    Initializer,
}

#[derive(Clone, Copy, PartialEq)]
enum ClassType {
    None,
    Class,
    Subclass,
}

/// Resolver: minimal implementation that records lexical distance for variable exprs.
pub struct Resolver {
    scopes: Vec<HashMap<String, bool>>, // bool => defined?
    current_function: FunctionType,
    current_class: ClassType,
    pub locals: HashMap<usize, usize>, // expr_id => distance
}

impl Resolver {
    pub fn new() -> Self {
        Self {
            scopes: Vec::new(),
            current_function: FunctionType::None,
            current_class: ClassType::None,
            locals: HashMap::new(),
        }
    }

    /// Resolve a list of statements (global (top-level) scope)
    pub fn resolve_statements(&mut self, statements: &[Stmt]) -> Result<(), ParseError> {
        debug!(
            "RESOLVER: begin resolving {} top-level statements",
            statements.len()
        );
        self.begin_scope();
        for (i, s) in statements.iter().enumerate() {
            debug!("RESOLVER: [top] stmt[{}] = {:?}", i, s);
            self.resolve_stmt(s)?;
        }
        self.end_scope();
        debug!("RESOLVER: finished resolving top-level");
        Ok(())
    }

    /// Resolve a single expression (used by the `evaluate` command).
    ///
    /// No scope is opened: a bare expression cannot declare variables, so
    /// names resolve as globals, exactly as the interpreter falls back to.
    pub fn resolve_expression(&mut self, expr: &Expr) -> Result<(), ParseError> {
        self.resolve_expr(expr)
    }

    fn resolve_stmt(&mut self, stmt: &Stmt) -> Result<(), ParseError> {
        debug!("RESOLVER: resolve_stmt -> {:?}", stmt);
        match stmt {
            Stmt::Block(stmts) => {
                debug!("RESOLVER: entering block with {} stmts", stmts.len());
                self.begin_scope();
                for s in stmts {
                    self.resolve_stmt(s)?;
                }
                self.end_scope();
                debug!("RESOLVER: left block");
                Ok(())
            }
            Stmt::Var { name, initializer } => {
                debug!("RESOLVER: var declaration '{}'", name);

                // If we're in the global (top-level) scope, allow it (do nothing).
                // If we're in an inner/local scope, treat it as a compile-time error.
                if let Some(scope) = self.scopes.last() {
                    if scope.contains_key(name) {
                        if self.scopes.len() > 1 {
                            return Err(ParseError::from(format!(
                                "Already a variable with this name : ({}) in this scope.",
                                name
                            )));
                        } else {
                            debug!("RESOLVER: top-level redeclare of '{}', allowing", name);
                        }
                    }
                }

                self.declare(name);
                if let Some(e) = initializer {
                    debug!("RESOLVER: resolving initializer for var '{}'", name);
                    self.resolve_expr(e)?;
                }
                self.define(name);
                debug!("RESOLVER: var '{}' defined", name);
                Ok(())
            }
            Stmt::Function { name, params, body } => {
                debug!("RESOLVER: function declaration '{}'", name);
                self.declare(name);
                self.define(name);

                self.resolve_function(params, body, FunctionType::Function)?;
                debug!("RESOLVER: function '{}' resolved", name);
                Ok(())
            }
            Stmt::Class {
                name,
                super_class,
                methods,
            } => {
                debug!(
                    "RESOLVER: class declaration '{}', super={:?}",
                    name, super_class
                );

                // Declare + define the class name in the enclosing scope BEFORE resolving the class body or later statements, so same-scope initializers can refer to the class identifier.
                self.declare(name);
                self.define(name);
                debug!(
                    "RESOLVER: class '{}' declared+defined in current scope",
                    name
                );

                let enclosing_class = self.current_class;
                self.current_class = ClassType::Class;

                // Resolve optional superclass first (if any)
                if let Some(sup) = super_class {
                    if matches!(sup.as_ref(), Expr::Variable { name: n, .. } if n == name) {
                        return Err(ParseError::from("A class can't inherit from itself."));
                    }
                    self.current_class = ClassType::Subclass;
                    debug!(
                        "RESOLVER: resolving superclass expression for class '{}': {:?}",
                        name, sup
                    );
                    self.resolve_expr(sup)?;
                }

                // Mirror the interpreter's `super` environment around subclass methods.
                if super_class.is_some() {
                    self.begin_scope();
                    self.define("super");
                }

                // Resolve methods - each method gets its own scope and a 'this' binding.
                for m in methods {
                    if let Stmt::Function {
                        name: method_name,
                        params,
                        body,
                    } = m
                    {
                        debug!(
                            "RESOLVER: resolving method '{}' for class '{}'",
                            method_name, name
                        );

                        let kind = if method_name == "init" {
                            FunctionType::Initializer
                        } else {
                            FunctionType::Method
                        };
                        self.resolve_function(params, body, kind)?;
                    } else {
                        debug!("RESOLVER: class contains non-function item: {:?}", m);
                    }
                }

                if super_class.is_some() {
                    self.end_scope();
                }

                self.current_class = enclosing_class;
                debug!("RESOLVER: completed class '{}'", name);
                Ok(())
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.resolve_expr(condition)?;
                self.resolve_stmt(then_branch)?;
                if let Some(else_b) = else_branch {
                    self.resolve_stmt(else_b)?;
                }
                Ok(())
            }
            Stmt::Print(e) | Stmt::Expression(e) => {
                self.resolve_expr(e)?;
                Ok(())
            }
            Stmt::While { condition, body } => {
                self.resolve_expr(condition)?;
                self.resolve_stmt(body)?;
                Ok(())
            }
            Stmt::Return(expr) => {
                if self.current_function == FunctionType::None {
                    return Err(ParseError::from("Can't return from top-level statement"));
                }
                if let Some(e) = expr {
                    if self.current_function == FunctionType::Initializer {
                        return Err(ParseError::from(
                            "Can't return a value from an initializer.",
                        ));
                    }
                    self.resolve_expr(e)?;
                }
                Ok(())
            }
        }
    }

    /// Resolve the parameters and body of a function or method in a new scope.
    fn resolve_function(
        &mut self,
        params: &[String],
        body: &[Stmt],
        kind: FunctionType,
    ) -> Result<(), ParseError> {
        let enclosing_function = self.current_function;
        self.current_function = kind;

        self.begin_scope();
        if matches!(kind, FunctionType::Method | FunctionType::Initializer) {
            self.define("this");
        }
        for p in params {
            if self.scopes.last().is_some_and(|s| s.contains_key(p)) {
                return Err(ParseError::from(format!(
                    "Already a variable with this name : ({}) in this scope.",
                    p
                )));
            }
            debug!("RESOLVER: function param '{}'", p);
            self.declare(p);
            self.define(p);
        }
        for s in body {
            self.resolve_stmt(s)?;
        }
        self.end_scope();

        self.current_function = enclosing_function;
        Ok(())
    }

    fn resolve_expr(&mut self, expr: &Expr) -> Result<(), ParseError> {
        debug!("RESOLVER: resolve_expr -> {:?}", expr);
        match expr {
            Expr::Variable { id, name } => {
                debug!(
                    "RESOLVER: resolving variable expr id={} name='{}'",
                    id, name
                );
                if !self.scopes.is_empty() {
                    if let Some(map) = self.scopes.last() {
                        if let Some(false) = map.get(name) {
                            debug!("RESOLVER: ERROR - Can't read local variable '{}' in its own initializer.", name);
                            return Err(ParseError::from(format!(
                                "Can't read local variable '{}' in its own initializer.",
                                name
                            )));
                        }
                    }
                }
                self.resolve_local(*id, name);
                Ok(())
            }
            Expr::Assign { id, name, value } => {
                debug!("RESOLVER: resolving assign expr id={} name='{}'", id, name);
                self.resolve_expr(value)?;
                self.resolve_local(*id, name);
                Ok(())
            }
            Expr::Literal(_) => Ok(()),
            Expr::Grouping(e) => self.resolve_expr(e),
            Expr::Unary { operator: _, right } => self.resolve_expr(right),
            Expr::Binary {
                left,
                operator: _,
                right,
            } => {
                self.resolve_expr(left)?;
                self.resolve_expr(right)
            }
            Expr::Logical {
                left,
                operator: _,
                right,
            } => {
                self.resolve_expr(left)?;
                self.resolve_expr(right)
            }
            Expr::Call { callee, arguments } => {
                self.resolve_expr(callee)?;
                for a in arguments {
                    self.resolve_expr(a)?;
                }
                Ok(())
            }
            Expr::Get { object, .. } => self.resolve_expr(object),
            Expr::Set { object, value, .. } => {
                self.resolve_expr(object)?;
                self.resolve_expr(value)
            }
            Expr::This => match self.current_class {
                ClassType::None => Err(ParseError::from("Can't use 'this' outside of a class.")),
                ClassType::Class | ClassType::Subclass => Ok(()),
            },
            Expr::Super { .. } => match self.current_class {
                ClassType::None => Err(ParseError::from("Can't use 'super' outside of a class.")),
                ClassType::Class => Err(ParseError::from(
                    "Can't use 'super' in a class with no superclass.",
                )),
                ClassType::Subclass => Ok(()),
            },
        }
    }

    fn resolve_local(&mut self, expr_id: usize, name: &str) {
        debug!(
            "RESOLVER: resolve_local lookup '{}' (expr_id={})",
            name, expr_id
        );
        for (i, scope) in self.scopes.iter().rev().enumerate() {
            if scope.contains_key(name) {
                self.locals.insert(expr_id, i);
                debug!("RESOLVER: -> resolved '{}' at distance {}", name, i);
                return;
            }
        }
        debug!("RESOLVER: -> '{}' not found in local scopes (global)", name);
    }

    fn begin_scope(&mut self) {
        debug!(
            "RESOLVER: begin_scope (depth now {})",
            self.scopes.len() + 1
        );
        self.scopes.push(HashMap::new());
    }
    fn end_scope(&mut self) {
        debug!("RESOLVER: end_scope (depth was {})", self.scopes.len());
        self.scopes.pop();
    }
    fn declare(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            if !scope.contains_key(name) {
                debug!("RESOLVER: declare '{}'", name);
                scope.insert(name.to_string(), false);
            } else {
                debug!(
                    "Already a variable with this name : ({}) in this scope.",
                    name
                );
            }
        } else {
            debug!("RESOLVER: declare '{}' (no scope present!)", name);
        }
    }
    fn define(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            debug!("RESOLVER: define '{}'", name);
            scope.insert(name.to_string(), true);
        } else {
            debug!("RESOLVER: define '{}' (no scope present!)", name);
        }
    }
}
