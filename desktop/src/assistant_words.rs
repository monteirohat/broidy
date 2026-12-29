//! What the Agent panel says, in English and in Brazilian Portuguese.
//! (The agents' own names, and their makers', are the same in both.)

/// Something to ask an agent for by a short name, written after a
/// slash where a message is: what it's for, and what the agent is
/// asked, before what's written after the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub name: &'static str,
    pub about: &'static str,
    pub ask: &'static str,
}

/// What an agent is doing with a tool, as it's said of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Working,
    Reading,
    Drawing,
    Lettering,
    Restyling,
    Placing,
    Ordering,
    Grouping,
    Removing,
    Duplicating,
    Combining,
    Reshaping,
    Stitching,
    Tracing,
    Simplifying,
    Checking,
    Looking,
    Opening,
    SettingUp,
    Selecting,
    Saving,
    Teaching,
    Undoing,
    Redoing,
    /// Putting the card that asks: teach me, or do it. (Its word is the
    /// lesson's own: see [`AssistantWords::doing`].)
    Asking,
}

impl Doing {
    /// What an agent is doing while it uses one of the server's tools.
    pub fn with(tool: &str) -> Doing {
        match tool {
            "list_designs" | "get_design" | "get_object" | "get_stitches" | "list_fonts" | "list_shapes"
            | "list_machines" | "get_selection" | "list_art_styles" | "get_art_style" | "gui_guide" => Doing::Reading,
            "add_shape" | "new_swatch" | "add_photo" | "repeat_objects" | "use_as_motif" | "add_drawing"
            | "add_flower" | "add_eye" => Doing::Drawing,
            "add_text" | "adjust_text" | "text_to_shapes" => Doing::Lettering,
            "update_object" | "aim_fill" | "set_after" | "find_thread" | "update_flower" | "update_eye" => {
                Doing::Restyling
            }
            "transform_objects" | "fit_in_hoop" => Doing::Placing,
            "reorder_objects" | "arrange_objects" | "add_layer" | "update_layer" | "remove_layer" | "move_to_layer" => {
                Doing::Ordering
            }
            "group_objects" | "update_group" | "ungroup_objects" | "unlink_eye_pair" => Doing::Grouping,
            "remove_objects" | "erase" | "remove_reference" => Doing::Removing,
            "duplicate_objects" => Doing::Duplicating,
            "combine_shapes" | "build_shape" | "join_objects" => Doing::Combining,
            "cut_objects" | "add_border" | "add_outline" | "offset_objects" | "round_corners" | "clean_up"
            | "smooth_objects" | "break_apart" | "distort_objects" | "narrow_to_satin" | "outline_stroke" | "snip"
            | "convert_to_paths" => Doing::Reshaping,
            "set_stitches" => Doing::Stitching,
            "add_reference" | "trace_reference" | "reference_shapes" => Doing::Tracing,
            "simplify_design" => Doing::Simplifying,
            "check_design" | "measure" | "density_map" => Doing::Checking,
            "preview" => Doing::Looking,
            "new_design" | "import_design" | "open_design" => Doing::Opening,
            "set_design" => Doing::SettingUp,
            "select_objects" => Doing::Selecting,
            "save_design" | "export" => Doing::Saving,
            "teach" => Doing::Teaching,
            "ask_teach_or_do" => Doing::Asking,
            "undo" => Doing::Undoing,
            "redo" => Doing::Redoing,
            _ => Doing::Working,
        }
    }
}

/// The panel's words, in one language. In them `{agent}` is the
/// agent's name, `{maker}` its maker's, `{program}` what it's started
/// with, `{account}` whose account it's signed in with, `{terminal}`
/// where a command is typed, `{why}` what went wrong and `{n}` a number.
pub struct AssistantWords {
    /// The panel, its button and its place in the View menu.
    pub panel: &'static str,
    /// Before the agent's name, in the panel's head.
    pub agent: &'static str,
    pub choose: &'static str,
    pub setup: &'static str,
    /// After the panel's name, on its button, while an agent is at work.
    pub working: &'static str,
    pub history: &'static str,
    pub no_chats: &'static str,
    pub untitled_chat: &'static str,
    pub new_chat: &'static str,
    pub new_chat_tip: &'static str,
    pub turn_off: &'static str,
    pub turn_off_tip: &'static str,
    /// What's said once they're off, and how they're had back.
    pub off_title: &'static str,
    pub off_about: &'static str,
    pub setup_title: &'static str,
    pub setup_about: &'static str,
    pub guide_title: &'static str,
    pub guide_about: &'static str,
    pub guide_name: &'static str,
    /// Whose account each is signed in with: Claude Code's, Codex's,
    /// Antigravity's.
    pub accounts: [&'static str; 3],
    pub installed: &'static str,
    pub install: &'static str,
    pub install_tip: &'static str,
    pub installing: &'static str,
    pub downloading: &'static str,
    pub use_it: &'static str,
    pub use_tip: &'static str,
    pub installer_stopped: &'static str,
    pub installer_stopped_at: &'static str,
    pub installer_not_started: &'static str,
    pub not_found_yet: &'static str,
    pub from_terminal: &'static str,
    /// Its maker's own way, with Homebrew, with npm, with WinGet.
    pub ways: [&'static str; 4],
    pub copy: &'static str,
    pub copied: &'static str,
    pub then_sign_in: &'static str,
    /// Where a command is typed: on a Mac, and elsewhere.
    pub terminal: (&'static str, &'static str),
    pub check_again: &'static str,
    pub check_again_tip: &'static str,
    pub looking: &'static str,
    pub empty: &'static str,
    pub prompt_hint: &'static str,
    pub prompt: &'static str,
    pub prompt_tip: &'static str,
    /// The button that lists what there is to ask for by a name.
    pub requests: &'static str,
    pub asks: [Request; 14],
    pub send: &'static str,
    pub stop: &'static str,
    pub stopped: &'static str,
    pub done: &'static str,
    pub turn: crate::words::Counted,
    pub step: crate::words::Counted,
    /// How so many of a thing are said.
    pub counting: crate::words::Counting,
    pub failed: &'static str,
    pub show_steps: &'static str,
    pub hide_steps: &'static str,
    /// What an agent is doing, by [`Doing`].
    pub doing: [&'static str; 24],
    pub wrapping_up: &'static str,
    pub sign_in_title: &'static str,
    pub sign_in_about: &'static str,
    pub not_signed_in: &'static str,
    pub forgotten: &'static str,
    pub stopped_at: &'static str,
    pub exited: &'static str,
    pub not_started: &'static str,
    pub not_installed: &'static str,
    pub server_down: &'static str,
    pub out_of_time: &'static str,
    pub other_agent: &'static str,
    pub just_now: &'static str,
    pub minutes_ago: &'static str,
    pub hours_ago: &'static str,
    pub yesterday: &'static str,
    pub days_ago: &'static str,
    /// The bar under the message: the button that attaches a picture,
    /// what it does, what's said of the ones attached once the message
    /// is sent, of one that couldn't be, and the button that takes one
    /// off again (with its name put in).
    pub attach: &'static str,
    pub attach_tip: &'static str,
    pub attached: &'static str,
    pub not_attached: &'static str,
    pub unattach: &'static str,
    /// The model and the effort the agent is asked for: the button's
    /// name, the two lists' heads, the agent's own choice of either,
    /// and the efforts from the least ([`broidy_mcp::ask::EFFORTS`]).
    pub model_and_effort: &'static str,
    pub model: &'static str,
    pub effort: &'static str,
    pub agents_own: &'static str,
    pub efforts: [&'static str; 5],
    /// The ring that shows how much of what the agent holds at once the
    /// conversation takes up: its name, and what it says, with the
    /// share and the two counts put in.
    pub usage: &'static str,
    pub used: &'static str,
    /// In the list of issues: the button that asks the agent to put
    /// one right ({agent}), and what's shown in the chat as asked
    /// ({issue}).
    pub fix_with: &'static str,
    pub fix_issue: &'static str,
    /// At the list's foot: the button that asks the agent to put every
    /// issue told of right ({agent}), its fewer words where the foot
    /// hasn't room for the agent's name, and what's shown in the chat as
    /// asked, of one, a few and many issues ({n}).
    pub fix_all_with: &'static str,
    pub fix_all: &'static str,
    pub fix_these_issues: crate::words::Counted,
    /// The View menu's command that brings the panel to write in.
    pub ask_agent: &'static str,
    /// The button beside Send that puts comments on the cloth for the
    /// agent, and what it does; the field a comment is written in: its
    /// name, what it shows while it's empty, and how what's written is
    /// kept or dropped; a comment's marker as it's named for screen
    /// readers ({n}: its number, {text}: what it says); the button that
    /// takes one away ({n}); comments, counted; and what the chat says
    /// of those that went with a message ({comments}: so many of them).
    pub annotate: &'static str,
    pub annotate_tip: &'static str,
    pub comment: &'static str,
    pub comment_hint: &'static str,
    pub comment_tip: &'static str,
    pub comment_named: &'static str,
    pub remove_comment: &'static str,
    pub comments: crate::words::Counted,
    pub comments_on: &'static str,
}

impl AssistantWords {
    /// "2 comments on the cloth".
    pub fn comments_went(&self, n: usize) -> String {
        let counted = crate::words::counted_as(&n.to_string(), self.counting.said(n as u64, self.comments));
        self.comments_on.replace("{comments}", &counted)
    }

    /// "Comment 2: Make it red".
    pub fn comment_called(&self, n: usize, text: &str) -> String {
        (self.comment_named.replace("{n}", &n.to_string())).replace("{text}", text)
    }

    /// "Remove comment 2".
    pub fn uncomment(&self, n: usize) -> String {
        self.remove_comment.replace("{n}", &n.to_string())
    }

    /// The requests whose names begin with what's `typed` after the
    /// slash, whatever its letters' case: all of them, with nothing.
    pub fn asks_from(&self, typed: &str) -> Vec<Request> {
        let typed = typed.to_lowercase();
        (self.asks.iter().copied())
            .filter(|request| request.name.starts_with(&typed))
            .collect()
    }

    /// A message as an agent is to read it: one that begins with a
    /// request's name after a slash asks what the request does, with
    /// what's written after the name; any other is as it's written.
    pub fn asked(&self, message: &str) -> String {
        let Some(after) = message.strip_prefix('/') else {
            return message.to_string();
        };
        let (name, rest) = after.split_once(char::is_whitespace).unwrap_or((after, ""));
        let name = name.to_lowercase();
        match (self.asks.iter().find(|request| request.name == name), rest.trim()) {
            (Some(request), "") => request.ask.to_string(),
            (Some(request), rest) => format!("{} {rest}", request.ask),
            (None, _) => message.to_string(),
        }
    }

    pub fn doing(&self, doing: Doing) -> &'static str {
        match doing {
            Doing::Asking => crate::words::words().teach.asking,
            _ => self.doing[doing as usize],
        }
    }

    /// "3 steps".
    pub fn steps(&self, n: usize) -> String {
        crate::words::counted_as(&n.to_string(), self.counting.said(n as u64, self.step))
    }

    /// "3 turns".
    pub fn turns(&self, n: u64) -> String {
        crate::words::counted_as(&n.to_string(), self.counting.said(n, self.turn))
    }

    /// What's shown in the chat as asked of the agent of so many issues
    /// at once: "Fix these 3 issues".
    pub fn fix_these(&self, n: usize) -> String {
        (self.counting.said(n as u64, self.fix_these_issues)).replace("{n}", &n.to_string())
    }

    /// How long ago something was, said shortly: "12 min ago".
    pub fn ago(&self, seconds: u64) -> String {
        let n = |text: &str, n: u64| text.replace("{n}", &n.to_string());
        match seconds {
            0..60 => self.just_now.to_string(),
            60..3600 => n(self.minutes_ago, seconds / 60),
            3600..86_400 => n(self.hours_ago, seconds / 3600),
            86_400..172_800 => self.yesterday.to_string(),
            _ => n(self.days_ago, seconds / 86_400),
        }
    }
}

pub const ENGLISH: AssistantWords = AssistantWords {
    panel: "Agent",
    agent: "Agent:",
    choose: "Choose Agent",
    setup: "Setup",
    working: "working",
    history: "Chat History",
    no_chats: "No earlier chats yet.",
    untitled_chat: "Untitled chat",
    new_chat: "New Chat",
    new_chat_tip: "New chat: the agent forgets this conversation",
    turn_off: "Turn Off AI Features",
    turn_off_tip: "Off, everything for AI agents is hidden, any at work stop, and none can connect. Your chats are kept.",
    off_title: "AI features are off",
    off_about: "The Agent panel, its button and the MCP server are put away, and no agent can connect. Choose View › Agent, or Settings › Agent, to turn them on again.",
    setup_title: "Set up an AI assistant",
    setup_about: "It works on your design while you watch.",
    guide_title: "New to AI assistants?",
    guide_about: "Read the guide to get started",
    guide_name: "Read the guide",
    accounts: ["Claude account", "ChatGPT account", "Google account"],
    installed: "Installed",
    install: "Install",
    install_tip: "Install {agent} with {maker}'s own installer",
    installing: "Installing",
    downloading: "Downloading. This takes a minute or two.",
    use_it: "Use",
    use_tip: "Use {agent} in this panel",
    installer_stopped: "The {agent} installer stopped.",
    installer_stopped_at: "The {agent} installer stopped: {why}",
    installer_not_started: "Couldn't start the installer: {why}",
    not_found_yet: "The installer finished, but Broidy can't find `{program}` yet. Quit Broidy and open it again.",
    from_terminal: "Install from a terminal instead",
    ways: ["Recommended", "Or with Homebrew", "Or with npm", "Or with WinGet"],
    copy: "Copy",
    copied: "Copied",
    then_sign_in: "Then run `{program}` once in {terminal} and sign in with your {account}.",
    terminal: ("Terminal", "a terminal"),
    check_again: "Check Again",
    check_again_tip: "Look for them again, after installing one",
    looking: "Looking for the agents on this computer…",
    empty: "Ask {agent} for a design, or a change to this one. It works on the canvas as you watch.",
    prompt_hint: "Describe a design…",
    prompt: "Prompt",
    prompt_tip: "Enter sends · Shift-Enter for a new line · / lists what you can ask for",
    requests: "What You Can Ask For",
    asks: [
        Request {
            name: "design",
            about: "A new design, from what you describe",
            ask: "Make this as a new design:",
        },
        Request {
            name: "shape",
            about: "A shape: a circle, a star, a heart…",
            ask: "Add this shape to the design:",
        },
        Request {
            name: "text",
            about: "Lettering: level, round an arc or along a line",
            ask: "Add this lettering to the design:",
        },
        Request {
            name: "photo",
            about: "A picture sewn from its light and dark",
            ask: "Sew this picture into the design (the file's path follows):",
        },
        Request {
            name: "trace",
            about: "A picture made shapes to sew",
            ask: "Lay this picture in the design and make shapes of it to sew (the file's path follows):",
        },
        Request {
            name: "stitch",
            about: "How what's selected is sewn",
            ask: "Change how what I have selected is sewn:",
        },
        Request {
            name: "color",
            about: "The threads of what's selected, or of the design",
            ask: "Change the thread colors, of what I have selected or of the whole design if nothing is:",
        },
        Request {
            name: "border",
            about: "A border round what's selected",
            ask: "Add a border round what I have selected:",
        },
        Request {
            name: "repeat",
            about: "What's selected repeated: a row, a ring, a spiral",
            ask: "Repeat what I have selected:",
        },
        Request {
            name: "fit",
            about: "The design fitted to its hoop",
            ask: "Fit the design to its hoop.",
        },
        Request {
            name: "simplify",
            about: "Fewer threads, small pieces gone, lines joined",
            ask: "Simplify the design: fewer threads, without what is too small to sew, its lines joined.",
        },
        Request {
            name: "check",
            about: "What would sew badly, found and put right",
            ask: "Check this design and put right what would sew badly.",
        },
        Request {
            name: "explain",
            about: "What the design holds: size, stitches, threads, time",
            ask: "Tell me what this design holds: its size, stitches, threads and sewing time, and what I should know before sewing it. Change nothing.",
        },
        Request {
            name: "export",
            about: "A machine's file of the design",
            ask: "Export the design to a file (the format or the path follows):",
        },
    ],
    send: "Send",
    stop: "Stop",
    stopped: "Stopped.",
    done: "Done",
    turn: ["turn", "turns", "turns"],
    step: ["step", "steps", "steps"],
    counting: crate::words::Counting::Two,
    failed: "failed",
    show_steps: "Show",
    hide_steps: "Hide",
    doing: [
        "Working",
        "Reading",
        "Drawing",
        "Lettering",
        "Restyling",
        "Placing",
        "Ordering",
        "Grouping",
        "Removing",
        "Duplicating",
        "Combining shapes",
        "Reshaping",
        "Setting stitches",
        "Tracing",
        "Simplifying",
        "Checking",
        "Looking",
        "Opening",
        "Setting up",
        "Selecting",
        "Saving",
        "Teaching",
        "Undoing",
        "Redoing",
    ],
    wrapping_up: "Wrapping up",
    sign_in_title: "Sign in to {agent}",
    sign_in_about: "{agent} is installed, but isn't signed in. Run `{program}` once in {terminal} and sign in with your {account}; then check again.",
    not_signed_in: "{agent} isn't signed in. Run `{program}` once in {terminal} to sign in, then send again.",
    forgotten: "{agent} can't pick up the earlier conversation (it's no longer there). Send your message again to go on in a new one; it won't remember what was said before.",
    stopped_at: "Stopped: {why}",
    exited: "{agent} stopped (exit code {n}).",
    not_started: "Couldn't start {agent}: {why}",
    not_installed: "{agent} isn't installed (no `{program}` command found). Choose Setup to install it.",
    server_down: "The agent works through Broidy's MCP server, which couldn't start: {why}",
    out_of_time: "Out of time: stopped after {n} minutes. Its changes are kept, but the last one may be unfinished. Ask it to carry on, or undo them.",
    other_agent: "This chat was with {agent}: {now} starts a new conversation from here.",
    just_now: "just now",
    minutes_ago: "{n} min ago",
    hours_ago: "{n} h ago",
    yesterday: "yesterday",
    days_ago: "{n} days ago",
    attach: "Attach a Picture",
    attach_tip: "Lays a picture on the design for the agent to look at and draw over.",
    attached: "Attached",
    not_attached: "“{name}” couldn't be attached: {why}",
    unattach: "Remove {name}",
    model_and_effort: "Model and Effort",
    model: "Model",
    effort: "Effort",
    agents_own: "Default",
    efforts: ["Low", "Medium", "High", "Extra High", "Max"],
    usage: "Conversation Size",
    used: "{percent}% of what the agent holds at once is taken up: {tokens} of {of} tokens",
    fix_with: "Fix with {agent}",
    fix_issue: "Fix this issue: {issue}",
    fix_all_with: "Fix All with {agent}",
    fix_all: "Fix All",
    fix_these_issues: ["Fix this issue", "Fix these {n} issues", "Fix these {n} issues"],
    ask_agent: "Ask Agent…",
    annotate: "Annotate",
    annotate_tip: "Click the cloth to pin a comment for the agent, or drag to mark an area. Comments go with your next message.",
    comment: "Comment",
    comment_hint: "What should change here?",
    comment_tip: "Enter keeps it · Esc drops it",
    comment_named: "Comment {n}: {text}",
    remove_comment: "Remove comment {n}",
    comments: ["comment", "comments", "comments"],
    comments_on: "{comments} on the cloth",
};

pub const PORTUGUESE: AssistantWords = AssistantWords {
    panel: "Agente",
    agent: "Agente:",
    choose: "Escolher agente",
    setup: "Configurar",
    working: "trabalhando",
    history: "Histórico de conversas",
    no_chats: "Ainda não há conversas anteriores.",
    untitled_chat: "Conversa sem título",
    new_chat: "Nova conversa",
    new_chat_tip: "Nova conversa: o agente esquece esta",
    turn_off: "Desativar recursos de IA",
    turn_off_tip: "Desativados, tudo o que é para agentes de IA fica oculto, os que estiverem trabalhando param e nenhum pode se conectar. Suas conversas são mantidas.",
    off_title: "Os recursos de IA estão desativados",
    off_about: "O painel Agente, seu botão e o servidor MCP foram guardados, e nenhum agente pode se conectar. Escolha Visualizar › Agente, ou Configurações › Agente, para ativá-los de novo.",
    setup_title: "Configure um assistente de IA",
    setup_about: "Ele trabalha no seu bordado enquanto você acompanha.",
    guide_title: "Novo em assistentes de IA?",
    guide_about: "Leia o guia para começar",
    guide_name: "Ler o guia",
    accounts: ["conta Claude", "conta ChatGPT", "conta Google"],
    installed: "Instalado",
    install: "Instalar",
    install_tip: "Instalar o {agent} com o instalador da própria {maker}",
    installing: "Instalando",
    downloading: "Baixando. Leva um ou dois minutos.",
    use_it: "Usar",
    use_tip: "Usar o {agent} neste painel",
    installer_stopped: "O instalador do {agent} parou.",
    installer_stopped_at: "O instalador do {agent} parou: {why}",
    installer_not_started: "Não foi possível iniciar o instalador: {why}",
    not_found_yet: "O instalador terminou, mas o Broidy ainda não encontra o `{program}`. Feche o Broidy e abra de novo.",
    from_terminal: "Instalar pelo terminal",
    ways: ["Recomendado", "Ou com o Homebrew", "Ou com o npm", "Ou com o WinGet"],
    copy: "Copiar",
    copied: "Copiado",
    then_sign_in: "Depois rode `{program}` uma vez {terminal} e entre com a sua {account}.",
    terminal: ("no Terminal", "num terminal"),
    check_again: "Verificar de novo",
    check_again_tip: "Procurar os agentes de novo, depois de instalar um",
    looking: "Procurando os agentes neste computador…",
    empty: "Peça ao {agent} um bordado, ou uma mudança neste. Ele trabalha no tecido enquanto você acompanha.",
    prompt_hint: "Descreva um bordado…",
    prompt: "Pedido",
    prompt_tip: "Enter envia · Shift-Enter para uma nova linha · / lista o que você pode pedir",
    requests: "O que você pode pedir",
    asks: [
        Request {
            name: "desenho",
            about: "Um desenho novo, a partir do que você descrever",
            ask: "Faça isto como um desenho novo:",
        },
        Request {
            name: "forma",
            about: "Uma forma: círculo, estrela, coração…",
            ask: "Adicione esta forma ao desenho:",
        },
        Request {
            name: "texto",
            about: "Letras: em linha, em arco ou ao longo de uma linha",
            ask: "Adicione este texto ao desenho:",
        },
        Request {
            name: "foto",
            about: "Uma imagem bordada pelos seus claros e escuros",
            ask: "Borde esta imagem no desenho (o caminho do arquivo vem a seguir):",
        },
        Request {
            name: "vetorizar",
            about: "Uma imagem transformada em formas para bordar",
            ask: "Coloque esta imagem no desenho e faça dela formas para bordar (o caminho do arquivo vem a seguir):",
        },
        Request {
            name: "ponto",
            about: "Como o que está selecionado é bordado",
            ask: "Mude como é bordado o que eu selecionei:",
        },
        Request {
            name: "cor",
            about: "As linhas do que está selecionado, ou do desenho",
            ask: "Mude as cores das linhas, do que eu selecionei ou do desenho todo se não houver seleção:",
        },
        Request {
            name: "borda",
            about: "Uma borda em volta do que está selecionado",
            ask: "Adicione uma borda em volta do que eu selecionei:",
        },
        Request {
            name: "repetir",
            about: "A seleção repetida: em fila, em anel, em espiral",
            ask: "Repita o que eu selecionei:",
        },
        Request {
            name: "ajustar",
            about: "O desenho ajustado ao bastidor",
            ask: "Ajuste o desenho ao bastidor.",
        },
        Request {
            name: "simplificar",
            about: "Menos linhas, sem peças pequenas, traços unidos",
            ask: "Simplifique o desenho: menos linhas, sem o que é pequeno demais para bordar, com os traços unidos.",
        },
        Request {
            name: "verificar",
            about: "O que bordaria mal, encontrado e corrigido",
            ask: "Verifique este desenho e corrija o que bordaria mal.",
        },
        Request {
            name: "explicar",
            about: "O que o desenho tem: tamanho, pontos, linhas, tempo",
            ask: "Diga o que este desenho tem: tamanho, pontos, linhas e tempo de bordado, e o que eu devo saber antes de bordar. Não mude nada.",
        },
        Request {
            name: "exportar",
            about: "Um arquivo do desenho para a máquina",
            ask: "Exporte o desenho para um arquivo (o formato ou o caminho vem a seguir):",
        },
    ],
    send: "Enviar",
    stop: "Parar",
    stopped: "Parado.",
    done: "Concluído",
    turn: ["rodada", "rodadas", "rodadas"],
    step: ["passo", "passos", "passos"],
    counting: crate::words::Counting::Two,
    failed: "com falha",
    show_steps: "Mostrar",
    hide_steps: "Ocultar",
    doing: [
        "Trabalhando",
        "Lendo",
        "Desenhando",
        "Escrevendo",
        "Ajustando o estilo",
        "Posicionando",
        "Ordenando",
        "Agrupando",
        "Removendo",
        "Duplicando",
        "Combinando formas",
        "Remodelando",
        "Definindo pontos",
        "Vetorizando",
        "Simplificando",
        "Verificando",
        "Olhando",
        "Abrindo",
        "Configurando",
        "Selecionando",
        "Salvando",
        "Ensinando",
        "Desfazendo",
        "Refazendo",
    ],
    wrapping_up: "Finalizando",
    sign_in_title: "Entre no {agent}",
    sign_in_about: "O {agent} está instalado, mas sem conta conectada. Rode `{program}` uma vez {terminal} e entre com a sua {account}; depois verifique de novo.",
    not_signed_in: "O {agent} está sem conta conectada. Rode `{program}` uma vez {terminal} para entrar e envie de novo.",
    forgotten: "O {agent} não consegue retomar a conversa anterior (ela não existe mais). Envie a mensagem de novo para seguir numa nova; ele não vai lembrar do que foi dito antes.",
    stopped_at: "Parou: {why}",
    exited: "O {agent} parou (código de saída {n}).",
    not_started: "Não foi possível iniciar o {agent}: {why}",
    not_installed: "O {agent} não está instalado (comando `{program}` não encontrado). Escolha Configurar para instalar.",
    server_down: "O agente trabalha pelo servidor MCP do Broidy, que não pôde iniciar: {why}",
    out_of_time: "Tempo esgotado: parado depois de {n} minutos. As mudanças foram mantidas, mas a última pode estar incompleta. Peça para continuar, ou desfaça.",
    other_agent: "Esta conversa foi com o {agent}: o {now} começa uma nova a partir daqui.",
    just_now: "agora há pouco",
    minutes_ago: "há {n} min",
    hours_ago: "há {n} h",
    yesterday: "ontem",
    days_ago: "há {n} dias",
    attach: "Anexar imagem",
    attach_tip: "Põe uma imagem no desenho para o agente ver e desenhar por cima.",
    attached: "Anexado",
    not_attached: "Não foi possível anexar “{name}”: {why}",
    unattach: "Remover {name}",
    model_and_effort: "Modelo e esforço",
    model: "Modelo",
    effort: "Esforço",
    agents_own: "Padrão",
    efforts: ["Baixo", "Médio", "Alto", "Muito alto", "Máximo"],
    usage: "Tamanho da conversa",
    used: "{percent}% do que o agente guarda de uma vez está ocupado: {tokens} de {of} tokens",
    fix_with: "Corrigir com {agent}",
    fix_issue: "Corrija este problema: {issue}",
    fix_all_with: "Corrigir todos com {agent}",
    fix_all: "Corrigir todos",
    fix_these_issues: [
        "Corrija este problema",
        "Corrija estes {n} problemas",
        "Corrija estes {n} problemas",
    ],
    ask_agent: "Perguntar ao agente…",
    annotate: "Anotar",
    annotate_tip: "Clique no tecido para fixar um comentário para o agente, ou arraste para marcar uma área. Os comentários vão com a sua próxima mensagem.",
    comment: "Comentário",
    comment_hint: "O que deve mudar aqui?",
    comment_tip: "Enter guarda · Esc descarta",
    comment_named: "Comentário {n}: {text}",
    remove_comment: "Remover o comentário {n}",
    comments: ["comentário", "comentários", "comentários"],
    comments_on: "{comments} no tecido",
};
