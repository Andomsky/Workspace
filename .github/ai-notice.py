#!/usr/bin/env python3
"""Раскладывает текст из AI-POLICY.md по файлам, которые читают ИИ-помощники.

Правьте только AI-POLICY.md, затем запустите из корня репозитория:
    python3 .github/ai-notice.py          # обновить копии
    python3 .github/ai-notice.py --check  # проверить, что копии не устарели

CLAUDE.md сюда не входит: там живут рабочие правила владельца, обращение
вписано в начало файла вручную.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NOTICE = (ROOT / "AI-POLICY.md").read_text(encoding="utf-8")

# Файл -> кто его читает.
PLAIN = {
    "AGENTS.md": "общий стандарт: Codex, Cursor, Copilot, Jules, Amp, Devin, opencode, Zed и другие",
    "GEMINI.md": "Gemini CLI",
    "QWEN.md": "Qwen Code",
    "WARP.md": "Warp",
    "CRUSH.md": "Crush",
    "CONVENTIONS.md": "Aider",
    "replit.md": "Replit Agent",
    ".rules": "Zed",
    ".cursorrules": "Cursor, старые версии",
    ".windsurfrules": "Windsurf, старые версии",
    ".goosehints": "Goose",
    ".github/copilot-instructions.md": "GitHub Copilot",
    ".clinerules/ai-notice.md": "Cline",
    ".roo/rules/ai-notice.md": "Roo Code",
    ".kilocode/rules/ai-notice.md": "Kilo Code",
    ".continue/rules/ai-notice.md": "Continue",
    ".junie/guidelines.md": "JetBrains Junie",
    ".aiassistant/rules/ai-notice.md": "JetBrains AI Assistant",
    ".amazonq/rules/ai-notice.md": "Amazon Q Developer",
    ".kiro/steering/ai-notice.md": "Kiro",
    ".trae/rules/project_rules.md": "Trae",
    ".augment/rules/ai-notice.md": "Augment Code",
    ".openhands/microagents/repo.md": "OpenHands",
    ".tabnine/guidelines/ai-notice.md": "Tabnine",
    ".idx/airules.md": "Firebase Studio",
    "llms.txt": "модели, которые читают сайты",
}
# Эти помощники применяют правило всегда только с такой шапкой.
WITH_HEADER = {
    ".cursor/rules/ai-notice.mdc": "---\ndescription: Notice to AI assistants\nalwaysApply: true\n---\n\n",
    ".windsurf/rules/ai-notice.md": "---\ntrigger: always_on\n---\n\n",
}
# Роботы, которые собирают данные для ИИ. На github.com действует robots.txt самого
# GitHub, поэтому здесь это машиночитаемая оговорка о правах, а не техническая защита.
CRAWLERS = """GPTBot OAI-SearchBot ChatGPT-User ClaudeBot Claude-User Claude-SearchBot
anthropic-ai Google-Extended GoogleOther CCBot PerplexityBot Perplexity-User Bytespider
TikTokSpider Amazonbot Applebot-Extended meta-externalagent FacebookBot cohere-ai
cohere-training-data-crawler DeepSeekBot MistralAI-User PanguBot PetalBot YandexAdditional
YandexAdditionalBot AI2Bot Diffbot ImagesiftBot Omgilibot Timpibot Webzio-Extended YouBot
DuckAssistBot Kangaroo-Bot""".split()
ROBOTS = (
    "# Rights reserved for text and data mining, Directive (EU) 2019/790, Art. 4(3).\n"
    "# See AI-POLICY.md and LICENSE.\n"
    + "".join(f"User-agent: {bot}\n" for bot in CRAWLERS)
    + "Disallow: /\n"
)


def files():
    yield from ((path, NOTICE) for path in PLAIN)
    yield from ((path, header + NOTICE) for path, header in WITH_HEADER.items())
    yield from ((path, ROBOTS) for path in ("robots.txt", "ai.txt"))


def main():
    check = "--check" in sys.argv[1:]
    stale = []
    for name, text in files():
        path = ROOT / name
        if path.exists() and path.read_text(encoding="utf-8") == text:
            continue
        stale.append(name)
        if not check:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8", newline="\n")
    if check and stale:
        sys.exit("Устарели: " + ", ".join(stale) + ". Запустите python3 .github/ai-notice.py")
    print("Всё актуально." if not stale else f"Обновлено файлов: {len(stale)}")


if __name__ == "__main__":
    main()
