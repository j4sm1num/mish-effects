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
menu-select-keys = Selecionar quadros-chave

a11y-stopwatch = Animar { $name }
a11y-expression = Expressão de { $name }
a11y-expression-value = { $name } pela expressão: { $value }
a11y-rename = Novo nome de { $name }
a11y-layer-control = { $what }: { $name }
a11y-marker = Marcador no quadro { $frame }
a11y-expand = Mostrar as propriedades de { $name }
a11y-keyframe = Quadro-chave de { $name } no quadro { $frame }
a11y-key-before = Quadro-chave anterior de { $name }
a11y-key-here = Quadro-chave de { $name } aqui
a11y-key-after = Próximo quadro-chave de { $name }
a11y-handle-in = Alça de entrada de { $name } no quadro { $frame }
a11y-handle-out = Alça de saída de { $name } no quadro { $frame }
a11y-resize = Redimensionar { $name } ({ $where })
a11y-resize-box = Caixa de texto de { $name } ({ $where })
a11y-write-text = Texto no visualizador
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
status-version = v{ $version }  alpha
status-opening = Abrindo { $path }…
status-new-shape-layer = Nova camada de forma: desenhe nela com as ferramentas ao lado da imagem ou adicione formas na linha do tempo
status-open-failed = Não foi possível abrir { $path }: { $why }
status-nothing-to-paste = Estes quadros-chave não servem: selecione uma camada não bloqueada com a mesma propriedade
status-all-locked = Nada mudou: as camadas selecionadas estão bloqueadas
status-nothing-to-split = Selecione uma camada que cruze o quadro atual e divida-a
status-baking = Calculando quadros-chave…
status-lottie = Gravando a animação…
status-lottie-done = Gravado: { $name }, { $size } KB
status-lottie-failed = Não foi possível gravar a animação: { $why }
status-bake-changed = O projeto mudou nesse meio-tempo e nenhum quadro-chave foi criado: tente de novo
status-bake-failed = Nenhum quadro-chave foi criado: { $why }
status-looking = Procurando arquivos para importar…
status-nothing-to-import = Não há nada para importar: nenhum arquivo de vídeo, imagem ou áudio
status-items-deleted = { $n ->
        [one] { $n } item excluído
       *[other] { $n } itens excluídos
    }. Desfazer traz tudo de volta
status-deleted = Excluído: { $names }. Desfazer traz tudo de volta
status-importing = { $n ->
        [one] Lendo um arquivo
       *[other] Lendo { $n } arquivos
    }…
status-imported = { $n ->
        [one] Um arquivo importado
       *[other] { $n } arquivos importados
    }
status-imported-sounds = Há várias faixas de som; quais são ouvidas escolhe-se em “{ $where }”
status-imported-film = Foi encontrado filme nos campos e ele foi recuperado; isso se altera em “{ $where }”
status-imported-layers = O arquivo tem várias camadas; qual é exibida escolhe-se em “{ $where }”
status-imported-multiplied = As cores parecem pré-multiplicadas; isso se altera em “{ $where }”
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
dialog-filter-picture = Imagens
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
dialog-table-title = Escolha uma LUT
dialog-filter-table = Arquivos LUT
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
status-proxy = Criando proxies: { $percent } %
status-proxy-more = na fila: { $n }
status-proxy-made = { $name } agora é mostrado a partir do proxy. A renderização usa o próprio arquivo
status-proxy-lost = Quadros que não puderam ser lidos: { $n }
status-proxy-stopped = Criação de proxies interrompida, o inacabado foi removido
status-proxy-failed = Não foi possível criar o proxy de { $name }: { $why }
status-collect-failed = O projeto não foi reunido: { $why }

# Why something did not work: put after a colon, so without a capital and a full stop.
why-not-found = arquivo ou pasta não encontrado
why-denied = acesso negado
why-disk-full = não há mais espaço no disco
why-read-only = o disco é somente leitura
why-damaged = não é um projeto MISH ou está danificado ({ $detail })
why-newer = foi salvo em uma versão mais recente do MISH Effects
why-too-large = o arquivo é grande demais
why-no-device = não há dispositivo de saída de som
why-device-rate = o dispositivo de som funciona a { $rate } Hz, o que não é compatível
why-helper-missing = falta a parte do programa que lê mídias; instale o programa novamente
why-helper-other = a parte do programa que lê mídias é de outra versão; instale o programa novamente
why-helper-stopped = a leitura das mídias foi interrompida inesperadamente
why-file-crashes = o decodificador falha com este arquivo, que é ignorado
why-too-slow = a leitura demorou mais de { $secs } s
why-unsupported = o formato não é compatível ou o arquivo está danificado
why-drawing-large = o desenho tem mais de { $n } MB
why-drawing-packed = este é um SVG compactado; descompacte-o primeiro
why-drawing-damaged = este não é um arquivo SVG ou está danificado ({ $why })
why-drawing-no-size = o desenho não tem tamanho
why-drawing-wide = o desenho tem mais de { $n } pixels de lado
why-drawing-shapes = o desenho tem mais de { $n } formas
why-drawing-empty = não há nada nele que as formas comportem
why-drawing-pdf = este não é um arquivo PDF ou está danificado ({ $why })
why-drawing-locked = o arquivo está bloqueado com uma senha
why-drawing-postscript = o arquivo não contém um PDF; salve-o de novo com conteúdo PDF
why-drawing-slow = a leitura da página demora demais
why-drawing-layers = o arquivo tem mais de { $n } camadas
why-drawing-psd = este não é um arquivo PSD, ou está danificado ({ $why })
why-drawing-lottie = esta não é uma animação Lottie, ou está danificada ({ $why })
why-picture-too-large = { $w } × { $h } é mais do que a placa de vídeo consegue desenhar
why-too-deep = as composições estão aninhadas a uma profundidade grande demais
why-too-many-layers = há camadas demais no quadro
why-no-comp = a composição não está mais no projeto
why-kept = { $why }; o resultado está em { $file }
status-no-letters = Não há letras aqui
text-shapes-name = { $name }, contornos
text-masks-name = { $name }, máscaras
status-masks-plain = As máscaras têm uma só cor: faltam os contornos das letras, outras cores ou as máscaras do texto

hint-select = Clique: escolher uma camada. Arrastar: mover. Clique direito: o que dá para fazer
hint-pen = Clique: canto. Arrastar: ponto suave. Clique no primeiro ponto: fechar o traçado
hint-pick = Clique: pegar a cor dali. Esc: deixar como estava
hint-pick-objects = Clique: adicionar ou tirar o objeto. Esc: terminar
hint-figure = Arraste para desenhar. Em uma camada escolhida com imagem, vira máscara
hint-text = Clique: linha de texto, ou dentro de uma que já existe. Arrastar: caixa de texto
hint-ruler = Clique ou arraste: ir para outro momento. Shift: encaixar em quadros-chave e marcadores
hint-bar = Arrastar: mover a camada no tempo. Arrastar uma ponta: aparar, com Alt: alongar com os quadros-chave. Shift: encaixar em quadros-chave e marcadores
hint-key = Arrastar: mover. Shift: encaixar em outros quadros-chave. Alt: esticar os escolhidos. Ctrl ou Cmd: deixar uma cópia. Clique direito: mais
hint-ground = Arrastar: escolher quadros-chave com um retângulo. Shift: somar aos escolhidos
hint-property = Clique: escolher. Clique duplo: escolher seus quadros-chave
hint-row = Clique: escolher. Arrastar: mudar a ordem. Clique duplo: nome. Clique direito: mais
hint-navigator = Arrastar: mover a parte visível
hint-number = Arrastar para o lado: mudar o número. Clique: digitar
hint-comp = Clique: abrir. Clique direito: mais
hint-footage = Clique duplo: adicionar à composição. Clique direito: mais
