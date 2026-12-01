//! A lint rule to detect "alias x as y" import clauses that can be replaced
//! with v1.4 "{ x as y }" imports.

use wdl_analysis::Diagnostics;
use wdl_analysis::Document;
use wdl_analysis::Example;
use wdl_analysis::LabeledSnippet;
use wdl_analysis::VisitReason;
use wdl_analysis::Visitor;
use wdl_ast::AstNode;
use wdl_ast::AstToken;
use wdl_ast::Diagnostic;
use wdl_ast::Severity;
use wdl_ast::SupportedVersion;
use wdl_ast::SyntaxKind;
use wdl_ast::v1::ImportAlias;
use wdl_ast::v1::ImportStatement;
use wdl_ast::version::V1;

use crate::Config;
use crate::Rule;
use crate::Tag;
use crate::TagSet;
use crate::config::UnnecessaryAliasClauseConfig;

/// The identifier for the description length rule.
const ID: &str = "UnnecessaryAliasClause";

/// Creates a description too long diagnostic.
fn unnecessary_alias_clause(
    severity: Severity,
    alias_node: ImportAlias,
    source: &str,
) -> Diagnostic {
    let (original, alias) = alias_node.names();

    Diagnostic::new(severity, "unnecessary `alias` clause")
        .with_rule(ID)
        .with_highlight(alias_node.span())
        .with_help("imports in this form may introduce extra items into the document's scope")
        .with_fix(format!(
            "rewrite the import statement as: `import {{ {} as {} }} from \"{source}\"",
            original.text(),
            alias.text()
        ))
}

/// Detects "alias x as y" import clauses that can be replaced.
#[derive(Debug, Clone)]
pub struct UnnecessaryAliasClauseRule {
    /// The document being checked.
    document: Option<Document>,
    /// The rule config.
    config: UnnecessaryAliasClauseConfig,
}

impl UnnecessaryAliasClauseRule {
    /// Creates a new instance of the rule.
    pub fn new(config: &Config) -> Self {
        Self {
            document: None,
            config: config.unnecessary_alias_clause.clone(),
        }
    }
}

impl Rule for UnnecessaryAliasClauseRule {
    fn id(&self) -> &'static str {
        ID
    }

    fn description(&self) -> &'static str {
        ""
    }

    fn explanation(&self) -> &'static str {
        "An import with an `alias` clause will still bring all of the source document's items into \
         scope and create a namespace. An import in the form `import { x as y } from \
         \"example.wdl\"` will _only_ bring `x` into scope (aliased as `y`)."
    }

    fn examples(&self) -> &'static [Example] {
        &[Example {
            negative: LabeledSnippet {
                label: None,
                snippet: r#"version 1.4

import "foo.wdl" alias Foo as FooAlias
"#,
            },
            revised: Some(LabeledSnippet {
                label: None,
                snippet: r#"version 1.4

import { Foo as FooAlias } from "foo.wdl"
"#,
            }),
        }]
    }

    fn tags(&self) -> TagSet {
        TagSet::new(&[Tag::Clarity, Tag::Style])
    }

    fn exceptable_nodes(&self) -> Option<&'static [SyntaxKind]> {
        Some(&[
            SyntaxKind::VersionStatementNode,
            SyntaxKind::ImportStatementNode,
        ])
    }

    fn related_rules(&self) -> &'static [&'static str] {
        &[]
    }
}

impl Visitor for UnnecessaryAliasClauseRule {
    fn reset(&mut self) {
        self.document = None;
    }

    fn document(
        &mut self,
        _: &mut Diagnostics,
        _: VisitReason,
        doc: &Document,
        _: SupportedVersion,
    ) {
        self.document = Some(doc.clone());
    }

    fn import_statement(
        &mut self,
        diagnostics: &mut Diagnostics,
        reason: VisitReason,
        stmt: &ImportStatement,
    ) {
        let doc = self.document.clone().unwrap();

        if reason != VisitReason::Enter
            || doc
                .version()
                .is_none_or(|version| version < SupportedVersion::V1(V1::Four))
        {
            return;
        }

        let Some(ns) = stmt.namespace().and_then(|(ns, _)| doc.namespace(&ns)) else {
            return;
        };

        let Some(source) = stmt.source().text() else {
            return;
        };

        if ns.used() && !self.config.check_used_namespaces {
            return;
        }

        for clause in stmt.aliases() {
            diagnostics.exceptable_add(
                unnecessary_alias_clause(self.config.diagnostic_severity(), clause, &source),
                stmt.inner(),
                &self.exceptable_nodes(),
            );
        }
    }
}
