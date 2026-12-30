// ExtendScript (roda dentro do Premiere). Carregado pelo painel com $.evalFile.
// Todas as funções devolvem texto simples: "OK:<n>" ou "ERR:<mensagem>".

// Caminho do .prproj aberto, ou "NONE" se o projeto não estiver salvo.
function getProjectPath() {
    if (!app.project || !app.project.path) {
        return "NONE";
    }
    return app.project.path;
}

// Procura uma bin pelo nome na raiz do projeto.
function findBinByName(name) {
    var root = app.project.rootItem;
    for (var i = 0; i < root.children.numItems; i++) {
        var child = root.children[i];
        if (child.name === name && child.type === 2) { // 2 = BIN
            return child;
        }
    }
    return null;
}

// Importa arquivos dentro da bin indicada, criando a bin se não existir.
// Confere pela contagem de itens da bin, porque importFiles pode retornar
// verdadeiro sem importar nada.
// files: array de caminhos absolutos.
function importFilesJSX(binName, files) {
    try {
        if (!app.project) {
            return "ERR:Abra um projeto no Premiere.";
        }

        var bin = findBinByName(binName);
        if (!bin) {
            bin = app.project.rootItem.createBin(binName);
        }
        if (!bin) {
            return "ERR:Não consegui criar a bin \"" + binName + "\".";
        }

        var before = bin.children.numItems;
        var ok = app.project.importFiles(files, true, bin, false);
        var after = bin.children.numItems;
        var added = after - before;

        if (!ok && added <= 0) {
            return "ERR:O Premiere não importou os arquivos.";
        }
        if (added < files.length) {
            return "ERR:Importei " + added + " de " + files.length + " arquivo(s).";
        }
        return "OK:" + added;
    } catch (e) {
        return "ERR:" + e.message;
    }
}
