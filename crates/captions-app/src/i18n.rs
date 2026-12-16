//! Runtime internationalization (English / Portuguese) for the Cadence desktop app.
//!
//! All source code, comments, and default UI strings across the workspace are written in English.
//! When `Language::En` is active, `tr` returns the English string directly with zero overhead.
//! When `Language::Pt` is active, `tr` resolves the Portuguese translation from this module.

use captions_core::project::Language;
use std::fmt::Display;

/// Translate a static English UI string into the active language.
pub fn tr(lang: Language, en: &'static str) -> &'static str {
    match lang {
        Language::En => en,
        Language::Pt => pt_lookup(en).unwrap_or(en),
    }
}

/// Translate a dynamic English string (such as a parameter label or enum display string).
pub fn tr_dyn(lang: Language, en: &str) -> String {
    match lang {
        Language::En => en.to_string(),
        Language::Pt => pt_lookup(en).unwrap_or(en).to_string(),
    }
}

/// Translate a template description by template ID when Portuguese is active.
pub fn tr_template_desc(lang: Language, id: &str, en_desc: &'static str) -> &'static str {
    match lang {
        Language::En => en_desc,
        Language::Pt => pt_template_desc(id).unwrap_or(en_desc),
    }
}

/// Translate a template format string with 1 positional argument `{0}`.
pub fn fmt1(lang: Language, en_tmpl: &'static str, a: impl Display) -> String {
    tr(lang, en_tmpl).replace("{0}", &a.to_string())
}

/// Translate a template format string with 2 positional arguments `{0}`, `{1}`.
pub fn fmt2(lang: Language, en_tmpl: &'static str, a: impl Display, b: impl Display) -> String {
    tr(lang, en_tmpl)
        .replace("{0}", &a.to_string())
        .replace("{1}", &b.to_string())
}

/// Translate a template format string with 3 positional arguments `{0}`, `{1}`, `{2}`.
pub fn fmt3(
    lang: Language,
    en_tmpl: &'static str,
    a: impl Display,
    b: impl Display,
    c: impl Display,
) -> String {
    tr(lang, en_tmpl)
        .replace("{0}", &a.to_string())
        .replace("{1}", &b.to_string())
        .replace("{2}", &c.to_string())
}

fn pt_template_desc(id: &str) -> Option<&'static str> {
    Some(match id {
        "typewriter" => "Letras surgem em sequência com cursor piscante.",
        "mask_rise" => "Cada linha sobe de dentro de uma máscara.",
        "scramble_decode" => "Caracteres aleatórios resolvem para o texto final.",
        "gradient_flow" => "Gradiente animado percorre o texto.",
        "word_stagger" => "Palavras entram em cascata com fade e subida.",
        "blur_in" => "Texto desfocado ganha nitidez.",
        "letter_bounce" => "Letras caem e quicam em cascata.",
        "marker_highlight" => "Marca-texto varre atrás das palavras.",
        "number_count_up" => "O primeiro número do texto conta de 0 até o valor.",
        "rotating_word" => "Palavra entre [a|b|c] alterna verticalmente.",
        "reveal" => "Wipe revela o texto.",
        "tracking_expand" => "Espaçamento entre letras expande com fade.",
        "outline_to_fill" => "O contorno é desenhado e depois preenchido.",
        "rgb_glitch" => "Canais RGB separados com fatias deslocadas.",
        "wave" => "Letras ondulam continuamente.",
        "letter_flip" => "Letras giram no eixo horizontal em cascata.",
        "slide_left_blur" => "Desliza para a esquerda ganhando nitidez.",
        "slide_right_blur" => "Desliza para a direita ganhando nitidez.",
        "slide_top_blur" => "Sobe ganhando nitidez.",
        "slide_bottom_blur" => "Desce ganhando nitidez.",
        "squiggle_underline" => "Sublinhado ondulado desenhado sob o texto.",
        "extrude_3d" => "Camadas empilhadas dão profundidade ao texto.",
        "zoom_punch" => "Escala alta com impacto e tremor.",
        "strike_replace" => "Use antigo|novo: o texto antigo é riscado e substituído.",
        "split_halves" => "Metades superior e inferior deslizam e se encontram.",
        "write_on" => "O traço percorre os contornos e depois preenche.",
        "box_flick" => "Caixa colorida varre, revela o texto e sai com flick.",
        "viral_mix" => "Composições editoriais empilhadas com tipografia mista, destaque e entrada com desfoque sincronizadas por palavra.",
        "karaoke_pop" => "Destaque instantâneo com pílula e impacto na palavra falada em tempo real.",
        "editorial_serif_mix" => "Combina sans-serif limpa com serif itálica nas palavras de destaque, com brilho suave ou pílula editorial.",
        "selection_box" => "Palavra de destaque em serif itálica envolvida por caixa de seleção estilo ferramenta de design com alças nos 4 cantos.",
        "torn_paper" => "Faixa recortada de papel editorial com bordas rasgadas, leve inclinação e palavra de destaque em carmim.",
        "spotlight_sweep" => "Feixe de luz pendular varre o título revelando letras com brilho metálico e faixa kicker luminosa opcional.",
        "stacked_echo" => "Palavra de impacto gigante ao fundo em cor vibrante enquanto o restante da frase sobrepõe nítido à frente.",
        "duo_invert" => "Tipografia cinética de alto contraste que inverte a polaridade entre fundo e texto a cada palavra falada.",
        "corner_crosshair" => "Faixa marca-texto amarelo-limão varrendo atrás do texto, emoldurada por 4 cruzetas de registro (+) nos cantos.",
        "numbered_badge" => "Pílula escura ou cartão de capítulo com selo numerado (01, 02...) e destaque automático em [variáveis].",
        "dark_pill_caption" => "Legenda compacta em pílula escura translúcida com destaque dinâmico na palavra falada (caixa sólida ou cor ativa).",
        "curved_arc" => "Título em arco circular elegante com rotação tangente por letra e pílula superior opcional estilo cinema.",
        "split_tier_headline" => "Lockup viral em 3 camadas: abertura discreta, palavra-chave central gigante com brilho e fechamento compacto.",
        "saas_rack_focus" => "Entrada estilo produto SaaS com foco óptico progressivo palavra por palavra, destaque em cor e cartão fosco opcional.",
        _ => return None,
    })
}

fn pt_lookup(en: &str) -> Option<&'static str> {
    Some(match en {
        // Language / Preferences
        "Preferences" => "Preferências",
        "Close" => "Fechar",
        "General" => "Geral",
        "AI & Automation" => "IA e Automações",
        "Language" => "Idioma",
        "Drag ← / → to adjust · Shift: fine · Double-click: reset" => "Arraste ← / → para ajustar · Shift: modo preciso · Clique duplo: redefinir",
        "Drag ← / → to adjust · Shift: fine" => "Arraste ← / → para ajustar · Shift: modo preciso",
        "Appearance & Accessibility" => "Aparência e Acessibilidade",
        "Light Mode" => "Modo Claro",
        "Reduce Motion" => "Reduzir Movimento",
        "Reduce Transparency" => "Reduzir Transparência",
        "Undo History" => "Histórico de Desfazer",
        "Undo steps" => "Passos de desfazer",
        " steps" => " passos",
        "Detected hardware" => "Hardware detectado",
        "On disk: {0}" => "Em disco: {0}",
        "Acceleration" => "Aceleração",
        "Auto" => "Auto",
        "Vulkan GPU" => "GPU Vulkan",
        "Allow system fonts in AI" => "Permitir fontes do sistema na IA",
        "Local Models (GGUF)" => "Modelos Locais (GGUF)",
        "Cancel" => "Cancelar",
        "Recommended" => "Recomendado",
        "Active" => "Ativo",
        "Use this model" => "Usar este modelo",
        "Delete" => "Excluir",
        "Model {0} removed from disk." => "Modelo {0} removido do disco.",
        "Download model" => "Baixar modelo",
        "Reopen AI setup guide" => "Reabrir guia inicial de IA",
        // AI tiers & presets
        "Light" => "Leve",
        "Balanced" => "Equilibrado",
        "Accurate" => "Preciso",
        "Automatic" => "Automático",
        "Dynamic Viral" => "Viral Dinâmico",
        "Editorial" => "Editorial",
        "Hook / Impact" => "Impacto / Gancho",
        "Minimalist" => "Minimalista",
        "Subtle" => "Sutil",
        "Bold" => "Ousada",
        "Word" => "Palavra",
        "Phrases" => "Frases",
        "Blocks" => "Blocos",
        "Square" => "Quadrado",
        "All" => "Todos",
        "Favorites" => "Favoritos",
        "Kinetic" => "Cinético",
        "Typography" => "Tipografia",
        "Effects" => "Efeitos",
        "Highlight" => "Destaque",
        "Style" => "Estilo",
        "Transcription" => "Transcrição",
        "Presets" => "Predefinições",
        "Templates" => "Modelos",
        "Show favorites only" => "Mostrar apenas favoritos",
        "Search template…" => "Buscar modelo…",
        "Clear search" => "Limpar busca",
        "No templates found" => "Nenhum modelo encontrado",
        "Try another search term or clear the filter." => "Tente outro termo ou limpe o filtro.",
        "Back to cue" => "Voltar à legenda",
        "custom" => "personalizado",
        "individual" => "individual",
        "Close word editor" => "Fechar editor de palavras",
        "Clear" => "Limpar",
        "Emphasis (★)" => "Destaque (★)",
        "New line" => "Nova linha",
        "Rotation" => "Rotação",
        "Start (s)" => "Início (s)",
        "End (s)" => "Fim (s)",
        "Parameters · {0}" => "Parâmetros · {0}",
        "Search system or OFL font…" => "Buscar fonte do sistema ou OFL…",
        "{0} fonts ({1} bundled OFL)" => "{0} fontes ({1} OFL incluídas)",
        "Weight {0}" => "Peso {0}",
        "Font weight" => "Peso da fonte",
        "Style & case" => "Estilo e capitalização",
        "Normal" => "Normal",
        "Italic" => "Itálico",
        "Size" => "Tamanho",
        "Letter spacing" => "Espaçamento entre letras",
        "Line height" => "Altura da linha",
        "Appearance" => "Aparência",
        "Solid Color" => "Cor sólida",
        "Gradient" => "Gradiente",
        "Fill" => "Preenchimento",
        "Colors" => "Cores",
        "Angle" => "Ângulo",
        "Opacity" => "Opacidade",
        "Stroke" => "Contorno",
        "Width" => "Largura",
        "Height" => "Altura",
        "Stroke origin" => "Origem do contorno",
        "Inner" => "Interno",
        "Center" => "Centro",
        "Outer" => "Externo",
        "Shadow" => "Sombra",
        "Blur" => "Desfoque",
        "Layout & Position" => "Layout e posição",
        "Top" => "Topo",
        "Bottom" => "Base",
        "Left" => "Esquerda",
        "Right" => "Direita",
        "Position X" => "Posição X",
        "Position Y" => "Posição Y",
        "Max width" => "Largura máxima",
        "Max lines" => "Máximo de linhas",
        "Words/line" => "Palavras por linha",
        "Timing & Animation" => "Tempo e animação",
        "Apply animation" => "Aplicar animação",
        "By cue" => "Por legenda",
        "By word" => "Por palavra",
        "Speed" => "Velocidade",
        "In" => "Entrada",
        "Hold (fixed)" => "Pausa (fixa)",
        "Out" => "Saída",
        "Duration (0=auto)" => "Duração (0=auto)",
        "Animation curve (presets & custom)" => "Curva de animação (predefinida e personalizada)",
        "Apply Style" => "Aplicar estilo",
        "Apply to all" => "Aplicar a todas",
        "Cue only" => "Somente legenda",
        "Word only" => "Somente palavra",
        "Reset" => "Redefinir",
        "Word-Level Transcription" => "Transcrição por palavra",
        "Audio source" => "Fonte de áudio",
        "Local file" => "Arquivo local",
        "Timeline track" => "Faixa da linha do tempo",
        "Change file…" => "Alterar arquivo…",
        "Choose file…" => "Escolher arquivo…",
        "Audio & Video" => "Áudio e vídeo",
        "Connect editor" => "Conectar editor",
        "Refresh tracks" => "Atualizar faixas",
        "Transcription model" => "Modelo de transcrição",
        "Speech language" => "Idioma da fala",
        "Portuguese (pt)" => "Português (pt)",
        "English (en)" => "Inglês (en)",
        "Spanish (es)" => "Espanhol (es)",
        "Generated cue format" => "Formato das legendas geradas",
        "Transcribe now" => "Transcrever agora",
        "Apply to captions" => "Aplicar às legendas",
        "Append" => "Adicionar",
        "Transcription History" => "Histórico de transcrições",
        "Remove from history" => "Remover do histórico",
        "Connect" => "Conectar",
        "Launch editor" => "Abrir editor",
        "Target & Output" => "Destino e saída",
        "Track:" => "Faixa:",
        "New video track" => "Nova faixa de vídeo",
        "Timeline placement" => "Posição na linha do tempo",
        "Start" => "Início",
        "Manual resolution" => "Resolução manual",
        "Reload" => "Atualizar",
        "Render Options" => "Opções de renderização",
        "Push selected cue only" => "Enviar apenas a legenda selecionada",
        "Export FCPXML Package (Resolve)…" => "Exportar pacote FCPXML (Resolve)…",
        "Export PNG sequences…" => "Exportar sequências PNG…",
        "Rendering…" => "Renderizando…",
        "Insert into Editor" => "Inserir no editor",
        "Disconnected · Configure" => "Desconectado · Configurar",
        "Connecting to {0}…" => "Conectando a {0}…",
        "Connected · {0} · {1} @ {2}fps" => "Conectado · {0} · {1} @ {2}fps",
        "Ready." => "Pronto.",
        "Save project (Ctrl+S)" => "Salvar projeto (Ctrl+S)",
        "Open project (Ctrl+O)" => "Abrir projeto (Ctrl+O)",
        "Redo (Ctrl+Shift+Z)" => "Refazer (Ctrl+Shift+Z)",
        "Undo (Ctrl+Z)" => "Desfazer (Ctrl+Z)",
        "Minimize" => "Minimizar",
        "Maximize" => "Maximizar",
        "Restore" => "Restaurar",
        "Help" => "Ajuda",
        "About Cadence" => "Sobre o Cadence",
        "Version" => "Versão",
        "Editors" => "Editores",
        "Export" => "Exportação",
        "Automation" => "Automação",
        "License" => "Licença",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_main_controls_and_preserves_format_arguments() {
        assert_eq!(tr(Language::En, "Templates"), "Templates");
        assert_eq!(tr(Language::Pt, "Templates"), "Modelos");
        assert_eq!(fmt1(Language::Pt, "Connecting to {0}…", "FilmCraft"), "Conectando a FilmCraft…");
        assert_eq!(tr(Language::Pt, "Unknown string"), "Unknown string");
    }
}
