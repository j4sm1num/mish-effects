# SPDX-License-Identifier: GPL-3.0-only
# The window itself: menus, buttons, the status bar, file dialogs, units.

app-name = MISH Effects

untitled = Sem título

menu-file = Arquivo
menu-edit = Editar
menu-tools = Ferramentas
menu-comp = Composição
menu-layer = Camada
menu-switches = Opções
menu-layer-time = Tempo
menu-anim = Animação
menu-view = Exibir
menu-time = Tempo
menu-window = Janela
menu-workspace = Espaço de trabalho
menu-help = Ajuda

a11y-stopwatch = Animar { $name }
a11y-rename = Novo nome de { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marcador no quadro { $frame }
a11y-expand = Mostrar as propriedades de { $name }
a11y-keyframe = Quadro-chave de { $name } no quadro { $frame }
a11y-handle-in = Alça de entrada de { $name } no quadro { $frame }
a11y-handle-out = Alça de saída de { $name } no quadro { $frame }
a11y-resize = Redimensionar { $name } ({ $where })
a11y-resize-box = Caixa de texto de { $name } ({ $where })
a11y-rotate = Girar { $name } ({ $where })
a11y-path-key = Quadro-chave da trajetória de { $name } no quadro { $frame }
a11y-tangent-in = Tangente de entrada de { $name } no quadro { $frame }
a11y-tangent-out = Tangente de saída de { $name } no quadro { $frame }
a11y-vertex = Vértice { $n } de { $name }
a11y-vertex-in = Tangente de entrada do vértice { $n } de { $name }
a11y-vertex-soft = Suavidade no vértice { $n } de { $name }
a11y-vertex-out = Tangente de saída do vértice { $n } de { $name }

tip-unsaved = Alterações não salvas

status-recovered = { $n ->
        [one] { $n } alteração não salva recuperada
       *[other] { $n } alterações não salvas recuperadas
    } do registro{ $skipped ->
        [0] {""}
       *[other] {" "}(não foi possível aplicar { $skipped })
    }
status-undone = Desfeito: { $what }
status-redone = Refeito: { $what }
status-saved = { $path } salvo
status-save-failed = Não foi possível salvar: { $why }
status-saving = Salvando { $path }…
status-save-in-use = Não salvo: { $path } está aberto em outra janela
status-journal-failed = Registro de falhas indisponível: { $why }
status-software-gpu = Renderização por software, nenhuma GPU encontrada · { $adapter }
status-no-gpu = Nenhum renderizador de GPU
status-no-sound = Reproduzindo sem som: { $why }
status-no-media = Não é possível mostrar a gravação: falta o assistente de mídia
status-version = v{ $version }  pre-alpha
status-opening = Abrindo { $path }…
status-new-shape-layer = Nova camada de forma: desenhe nela com as ferramentas ao lado da imagem ou adicione formas na linha do tempo
status-open-failed = Não foi possível abrir { $path }: { $why }
status-nothing-to-paste = Estes quadros-chave não servem: selecione uma camada não bloqueada com a mesma propriedade
status-all-locked = Nada mudou: as camadas selecionadas estão bloqueadas
status-nothing-to-split = Selecione uma camada que cruze o quadro atual e divida-a
status-looking = Procurando arquivos para importar…
status-nothing-to-import = Não há nada para importar: nenhum arquivo de vídeo, imagem ou áudio
status-items-deleted = { $n ->
        [one] { $n } item excluído
       *[other] { $n } itens excluídos
    }. Desfazer traz tudo de volta
status-importing = { $n ->
        [one] Lendo um arquivo
       *[other] Lendo { $n } arquivos
    }…
status-imported = { $n ->
        [one] Um arquivo importado
       *[other] { $n } arquivos importados
    }
status-import-failed = { $n ->
        [one] Não foi possível importar um arquivo
       *[other] Não foi possível importar { $n } arquivos
    }: { $why }

drop-hint = Solte para importar ou para abrir um projeto

button-close = Fechar
button-cancel = Cancelar
button-ok = OK
button-save = Salvar
button-replace = Substituir

size-kb = { $n } KB

ago-now = agora mesmo
ago-minutes = há { $n } min
ago-hours = há { $n } h
ago-days = { $n ->
        [one] há um dia
       *[other] há { $n } dias
    }

dialog-open-title = Abrir um projeto
dialog-save-title = Salvar o projeto
dialog-import-title = Importar arquivos
dialog-import-folder-title = Importar uma pasta
dialog-export-title = Exportar a composição
dialog-filter-project = Projeto MISH
dialog-filter-media = Arquivos de vídeo, imagem e áudio
dialog-filter-all = Todos os arquivos

unit-seconds = {" "}s

size-hd = Full HD
size-uhd = 4K UHD
size-720 = HD 720
size-square = Quadrado
size-vertical = Vertical 9:16
size-4-5 = Retrato 4:5
size-custom = Personalizado

size-mb = { $n } MB
size-gb = { $n } GB

dialog-replace-title = Escolha um arquivo
dialog-find-title = Onde procurar os arquivos ausentes
dialog-collect-title = Onde colocar a pasta com o projeto

status-replaced = Arquivo substituído
status-finding = Procurando os arquivos ausentes…
status-found = { $n } de { $all } arquivos ausentes encontrados
status-collecting = Copiando arquivos: { $percent } %
status-collected = { $n ->
        [one] { $n } arquivo copiado
       *[other] { $n } arquivos copiados
    }, { $size }: { $path }
status-collect-missing = { $n ->
        [one] { $n } arquivo não foi encontrado
       *[other] { $n } arquivos não foram encontrados
    }
status-collect-stopped = Cópia interrompida, a nova pasta foi removida
status-collect-failed = O projeto não foi reunido: { $why }
