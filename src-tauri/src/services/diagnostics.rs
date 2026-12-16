pub fn analyze(log: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = log.to_lowercase();
    if lower.contains("outofmemoryerror") || lower.contains("java heap space") {
        out.push("Не хватает памяти: увеличьте -Xmx в настройках Java.".into());
    }
    if lower.contains("unsupportedclassversion") {
        out.push("Неподходящая версия Java: выберите Java 17+ для современных версий.".into());
    }
    if lower.contains("mod") && (lower.contains("duplicate") || lower.contains("conflict")) {
        out.push("Конфликт модов: проверьте дубликаты и зависимости в каталоге модов.".into());
    }
    if lower.contains("glfw") || lower.contains("opengl") {
        out.push("Проблема с графикой: обновите драйвер видеокарты или смените режим OpenGL.".into());
    }
    if out.is_empty() {
        out.push("Явных известных проблем не найдено. Приложите полный crash-report.".into());
    }
    out
}
