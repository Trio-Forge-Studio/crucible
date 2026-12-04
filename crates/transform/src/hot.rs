use std::collections::HashSet;
use std::path::Path;

use crucible_compiler::extension::{ExtractCx, File, Kind, ModifierFlags, Node, NodeFlags, Op, SymbolFlags, TypeFlags};

use crate::Code;
use crate::lints::{FRAME_SIGNALS, lineage};

const FRAME_HOOKS: &[&str] = &["update", "fixedUpdate", "lateUpdate", "preRender"];
const COLD_HOOKS: &[&str] = &["awake", "onEnable", "start", "onDisable", "onDestroy", "onShutdown"];

pub(crate) fn check(cx: &mut ExtractCx<'_>, file: File) {
    let path = file.path();
    if !cx.is_game() || path.contains("/node_modules/") {
        return;
    }
    let config = cx.config_dir();
    let project = cx.package_dir(&config.join("tsconfig.json")).unwrap_or(config);
    let relative = Path::new(&path)
        .strip_prefix(project)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .unwrap_or(path);
    let (stem, extension) = relative.rsplit_once('.').unwrap_or((&relative, "ts"));
    let (base, side_suffix) = stem
        .strip_suffix(".server")
        .map(|base| (base, ".server"))
        .or_else(|| stem.strip_suffix(".client").map(|base| (base, ".client")))
        .unwrap_or((stem, ""));
    let rename =
        (!base.ends_with(".hot")).then(|| format!("Rename {relative} to {base}.hot{side_suffix}.{extension}."));
    Hot { cx, rename }.visit(file.root(), false);
}

struct Hot<'a, 'x> {
    cx: &'a mut ExtractCx<'x>,
    rename: Option<String>,
}

impl Hot<'_, '_> {
    fn visit(&mut self, n: Node, mut in_hot_body: bool) {
        if n.is_type_node()
            || matches!(n.kind(), Kind::InterfaceDeclaration | Kind::TypeAliasDeclaration)
            || n.flags().intersects(NodeFlags::Ambient)
        {
            return;
        }
        if n.kind() == Kind::CallExpression
            && self.rename.is_some()
            && let Some(reason) = self.frame_call(n)
        {
            self.name_error(n, &reason);
        }
        if in_hot_body && let Some(reason) = self.allocation(n) {
            self.report(n, Code::Rule(44), &format!("{reason} allocates in hot code."));
        }
        if n.is_function_like() {
            if n.body().is_none() {
                return;
            }
            let method = n.kind() == Kind::MethodDeclaration && !n.modifier_flags().intersects(ModifierFlags::Static);
            let name = n.name().and_then(|name| self.key(name)).unwrap_or_default();
            let owner =
                n.parent().filter(|p| method && matches!(p.kind(), Kind::ClassDeclaration | Kind::ClassExpression));
            let hook = (FRAME_HOOKS.contains(&name) || COLD_HOOKS.contains(&name))
                && owner.is_some_and(|class| lineage(self.cx, class, &mut Vec::new()).is_some());
            if hook && FRAME_HOOKS.contains(&name) {
                let class = owner.and_then(|class| class.name()).map_or("This class", |name| name.text());
                self.name_error(n, &format!("{class} overrides {name}, which runs every frame."));
                in_hot_body = true;
            } else if (hook && COLD_HOOKS.contains(&name)) || n.kind() == Kind::Constructor {
                in_hot_body = false;
            } else {
                in_hot_body |= self.rename.is_none();
            }
        } else if n.kind() == Kind::PropertyDeclaration {
            in_hot_body = false;
        }
        n.for_each_child(&mut |child| self.visit(child, in_hot_body));
    }

    fn name_error(&mut self, n: Node, reason: &str) {
        if let Some(rename) = &self.rename {
            self.report(n, Code::Rule(43), &format!("{reason} {rename}"));
        }
    }

    fn report(&mut self, n: Node, code: Code, message: &str) {
        let (code, message) = code.render(message);
        self.cx.report(n, code, &message);
    }

    fn member(&mut self, n: Node) -> Option<(Node, &'static str)> {
        let n = unwrap(n);
        let name = match n.kind() {
            Kind::PropertyAccessExpression => n.name()?.text(),
            Kind::ElementAccessExpression => self.cx.type_at(n.argument_expression()).literal_string()?,
            _ => return None,
        };
        Some((n.expression(), name))
    }

    fn key(&mut self, n: Node) -> Option<&'static str> {
        match n.kind() {
            Kind::Identifier | Kind::StringLiteral => Some(n.text()),
            Kind::ComputedPropertyName => self.cx.type_at(n.expression()).literal_string(),
            _ => None,
        }
    }

    fn frame_call(&mut self, n: Node) -> Option<String> {
        let (receiver, method) = self.member(n.expression())?;
        if method == "BindToRenderStep" && self.run_service(receiver) {
            return Some("RunService.BindToRenderStep runs its callback every frame.".to_owned());
        }
        if !matches!(method, "Connect" | "Once" | "ConnectParallel") {
            return None;
        }
        let signal = self.frame_signal(receiver, &mut HashSet::new())?;
        Some(format!("RunService.{signal} is a frame signal."))
    }

    fn frame_signal(&mut self, n: Node, seen: &mut HashSet<Node>) -> Option<&'static str> {
        let n = unwrap(n);
        if let Some((receiver, signal)) = self.member(n) {
            return (FRAME_SIGNALS.contains(&signal) && self.run_service(receiver)).then_some(signal);
        }
        if n.kind() != Kind::Identifier || !seen.insert(n) {
            return None;
        }
        let symbol = self.cx.symbol_at(n)?;
        let declaration = self.cx.aliased(symbol).value_declaration()?;
        if declaration.kind() != Kind::VariableDeclaration
            || !declaration.combined_node_flags().intersects(NodeFlags::Const)
        {
            return None;
        }
        self.frame_signal(declaration.initializer()?, seen)
    }

    fn run_service(&mut self, n: Node) -> bool {
        let value = self.cx.type_at(n);
        if value.flags().intersects(TypeFlags::Any) {
            return false;
        }
        let Some(service) = self.cx.resolve_name("RunService", None, SymbolFlags::Type) else { return false };
        let service = self.cx.declared_type_of_symbol(service);
        let value = self.cx.non_nullable_type(value);
        self.cx.is_type_assignable_to(value, service)
    }

    fn allocation(&mut self, n: Node) -> Option<String> {
        let reason = match n.kind() {
            Kind::ObjectLiteralExpression if !assignment_pattern(n) => "An object literal",
            Kind::ArrayLiteralExpression if !assignment_pattern(n) => "An array literal",
            Kind::NewExpression if !self.roblox_datatype(n) => "This constructor call",
            Kind::SpreadElement | Kind::SpreadAssignment | Kind::JsxSpreadAttribute => "Spread or rest syntax",
            Kind::BindingElement | Kind::Parameter if n.is_rest() => "Rest syntax",
            Kind::FunctionExpression | Kind::ArrowFunction => "A closure",
            Kind::FunctionDeclaration if n.body().is_some() => "A nested function",
            Kind::ClassDeclaration | Kind::ClassExpression => "A nested class",
            Kind::TemplateExpression => "A template string",
            Kind::BinaryExpression
                if matches!(n.operator(), Op::Add | Op::AddAssign) && self.cx.is_string_concatenation(n) =>
            {
                "String concatenation"
            }
            Kind::CallExpression => return self.array_method(n).map(|name| format!("Array.{name}()")),
            _ => return None,
        };
        Some(reason.to_owned())
    }

    fn array_method(&mut self, n: Node) -> Option<&'static str> {
        if let Some(method) = self.cx.allocating_array_method(n) {
            return Some(method);
        }
        let (array, method) = self.member(n.expression())?;
        if !matches!(method, "slice" | "concat" | "flat" | "flatMap") {
            return None;
        }
        let ty = self.cx.type_at(array);
        let ty = self.cx.non_nullable_type(ty);
        let readonly = self.cx.resolve_name("ReadonlyArray", None, SymbolFlags::Type);
        (self.cx.is_array_type(ty) || ty.is_tuple_type() || readonly.is_some_and(|symbol| ty.symbol() == Some(symbol)))
            .then_some(method)
    }

    fn roblox_datatype(&mut self, n: Node) -> bool {
        let Some(signature) = self.cx.signature_at(n).declaration() else { return false };
        self.cx.package_of(signature).as_deref() == Some("@rbxts/types")
            && signature.parent().and_then(|p| p.name()).is_none_or(|name| name.text() != "InstanceConstructor")
    }
}

fn unwrap(mut n: Node) -> Node {
    while matches!(
        n.kind(),
        Kind::ParenthesizedExpression
            | Kind::AsExpression
            | Kind::TypeAssertionExpression
            | Kind::NonNullExpression
            | Kind::SatisfiesExpression
    ) {
        n = n.expression();
    }
    n
}

fn assignment_pattern(n: Node) -> bool {
    let Some(parent) = n.parent() else { return false };
    match parent.kind() {
        Kind::BinaryExpression => parent.operator() == Op::Assign && parent.left() == n,
        Kind::ArrayLiteralExpression | Kind::ParenthesizedExpression => assignment_pattern(parent),
        Kind::PropertyAssignment if parent.initializer() == Some(n) => parent.parent().is_some_and(assignment_pattern),
        _ => false,
    }
}
