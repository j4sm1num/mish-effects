# SPDX-License-Identifier: GPL-3.0-only
# Panels other than the timeline and the viewer.

panel-hide = Ocultar painel
panel-divider = Divisor de painéis
panel-project = Projeto
panel-composition = Composição
panel-timeline = Linha do tempo
panel-properties = Propriedades
panel-effect-controls = Controles de efeitos
panel-expression = Expressão
panel-effects = Efeitos e predefinições
panel-render-queue = Fila de renderização
panel-align = Alinhar
panel-character = Caractere
panel-paragraph = Parágrafo
panel-info = Informações
panel-audio = Áudio
panel-preview = Visualização

align-to = Alinhar a
align-to-comp = Composição
align-to-selection = Seleção
align-distribute = Distribuir
align-left = Alinhar bordas esquerdas
align-center = Alinhar centros na horizontal
align-right = Alinhar bordas direitas
align-top = Alinhar bordas superiores
align-middle = Alinhar centros na vertical
align-bottom = Alinhar bordas inferiores

spread-left = Distribuir bordas esquerdas
spread-center = Distribuir centros na horizontal
spread-right = Distribuir bordas direitas
spread-top = Distribuir bordas superiores
spread-middle = Distribuir centros na vertical
spread-bottom = Distribuir bordas inferiores

empty-no-project = Nenhum projeto aberto
empty-open-hint = Abra um com  mish --open project.mish
empty-project = O projeto está vazio
empty-project-hint = Importe arquivos ou solte-os na janela
empty-no-comp = Nenhuma composição selecionada
empty-pick-comp = Escolha uma no painel Projeto
empty-no-layers = Nenhuma camada
empty-no-layer-selected = Nenhuma camada selecionada

info-pointer = Sob o ponteiro
info-position = Posição
info-color = Cor
info-channels = Canais
info-layer = Camada selecionada
info-in = Primeiro quadro
info-out = Último quadro
info-duration = Duração

audio-output = Saída
audio-left = E
audio-right = D
audio-layer = Camada selecionada
audio-no-layer = Selecione uma camada com som

preview-playback = Reprodução
preview-range = Intervalo
preview-range-work-area = Área de trabalho
preview-range-whole = Composição inteira
preview-range-from-here = A partir do tempo atual
preview-loop = Repetir
preview-sound = Reproduzir som
preview-picture = Imagem
preview-resolution = Resolução
preview-resolution-tip = Resoluções menores são renderizadas mais rápido. A exportação sempre usa o tamanho completo
preview-res-auto = Automática
preview-adaptive = Reduzir a resolução ao arrastar
preview-adaptive-tip = Só se os quadros demorarem a acompanhar o ponteiro. Volta a ser completa ao soltar
preview-ahead = Renderizar adiante quando ocioso
preview-ahead-tip = Os quadros em torno do atual, depois todo o intervalo, até a memória de quadros quase encher

empty-no-text-layer = Nenhuma camada de texto selecionada

footage-audio = áudio

prop-anchor = Ponto de ancoragem
prop-transform = Transformar
prop-position = Posição
prop-position-x = Posição X
prop-position-y = Posição Y
prop-position-z = Posição Z
prop-scale = Escala
prop-rotation = Rotação
prop-opacity = Opacidade
prop-layer-name = Nome da camada
prop-text = Texto
prop-font = Fonte
prop-font-style = Estilo da fonte
font-search = Buscar uma fonte
font-missing = “{ $font }” não está neste computador. { $shown } é mostrada no lugar.
prop-font-size = Tamanho
prop-tracking = Espaçamento
prop-time-remap = Remapeamento de tempo
prop-audio = Áudio
prop-audio-levels = Níveis de áudio
prop-leading = Entrelinha
prop-leading-auto = Auto
prop-baseline-shift = Linha de base
prop-char-width = Largura
prop-char-height = Altura
prop-indent-left = Recuo à esquerda
prop-indent-right = Recuo à direita
prop-indent-first = Primeira linha
prop-space-before = Espaço antes
prop-space-after = Espaço depois
prop-box-size = Tamanho da caixa
prop-box-position = Posição da caixa
prop-box-width = Largura da caixa
prop-box-height = Altura da caixa
text-in-box = Em uma caixa
text-in-box-tip = As linhas quebram nos lados da caixa. Com a ferramenta Texto, as alças mudam o tamanho dela.
text-left-out = { $n ->
        [one] { $n } linha não cabe na caixa
       *[other] { $n } linhas não cabem na caixa
    }
prop-fill = Preenchimento
prop-stroke-color = Cor do traçado
text-stroke-above = Traçado sobre o preenchimento
values-mixed = Vários
prop-justify = Alinhamento
prop-solid = Sólido
prop-color = Cor
prop-masks = Máscaras
prop-effects = Efeitos
prop-contents = Conteúdo
prop-path = Caminho
prop-path-vertices = { $n ->
        [one] { $n } vértice
       *[other] { $n } vértices
    }
prop-feather = Difusão
prop-expansion = Expansão
prop-size = Tamanho
prop-roundness = Arredondamento
prop-points = Pontas
prop-outer-radius = Raio externo
prop-inner-radius = Raio interno
prop-outer-roundness = Arredondamento externo
prop-inner-roundness = Arredondamento interno
prop-skew = Inclinação
prop-skew-axis = Eixo de inclinação
prop-gradient = Cores
prop-gradient-start = Ponto inicial
prop-gradient-end = Ponto final
prop-stroke-width = Largura do traçado
prop-miter-limit = Limite de ponta
prop-dash = Traço
prop-gap = Vão
prop-dash-offset = Deslocamento do traço
prop-taper-start = Comprimento inicial
prop-taper-start-width = Largura inicial
prop-taper-start-ease = Suavização inicial
prop-taper-end = Comprimento final
prop-taper-end-width = Largura final
prop-taper-end-ease = Suavização final
prop-wave-amount = Intensidade da onda
prop-wave-length = Comprimento de onda
prop-wave-phase = Fase da onda
prop-vertices = Vértices
vertices-x = Vértices, X
vertices-y = Vértices, Y
vertices-width = Vértices, largura
vertices-height = Vértices, altura
vertices-feather = Vértices, difusão
vertices-turn = Girar vértices em
prop-trim-start = Início
prop-trim-end = Fim
prop-trim-offset = Deslocamento
prop-copies = Cópias
prop-copy-offset = Deslocamento das cópias
prop-start-opacity = Opacidade inicial
prop-end-opacity = Opacidade final
prop-radius = Raio
prop-amount = Quantidade
prop-wave-size = Tamanho
prop-ridges = Pontas por segmento
prop-detail = Pontos por segmento
prop-pucker = Força
prop-angle = Ângulo
prop-center = Centro
prop-wiggles = Oscilações por segundo
prop-correlation = Correlação
prop-time-phase = Fase no tempo
prop-space-phase = Fase ao longo do caminho
prop-seed = Semente aleatória

gradient-add = Clique para adicionar uma cor
gradient-stop = Cor { $n }
gradient-place = Posição
gradient-delete = Excluir cor

justify-left = Esquerda
justify-center = Centro
justify-right = Direita
justify-last-left = Justificar, última linha à esquerda
justify-last-center = Justificar, última linha centralizada
justify-last-right = Justificar, última linha à direita
justify-all = Justificar todas as linhas

text-default = Título

colour-shade = Saturação e brilho
colour-hue = Matiz
colour-hex = Cor como texto, por exemplo #FF8000

expression-button = Expressão. Arraste até outra propriedade para vincular as duas
expression-none = Nenhuma propriedade escolhida
expression-none-hint = Clique em = ao lado de uma propriedade para escrever uma expressão para ela
expression-hint = wiggle(2, 30)
expression-on = A expressão está ativada
expression-is-off = A expressão está desativada
expression-link = Arraste até uma propriedade ou camada para escrever o nome dela
expression-insert = Inserir
expression-remove = Remover a expressão
expression-apply = Aplicar
expression-gives = Resultado: { $value }
expression-wrong-at = Linha { $line }, coluna { $column }: { $why }
expression-problems = { $n ->
    [one] { $n } expressão não funciona
   *[other] { $n } expressões não funcionam
}
expression-menu-property = Propriedade
expression-menu-layer = Camada
expression-menu-transform = Transformar
expression-menu-comp = Composição
expression-menu-functions = Funções
