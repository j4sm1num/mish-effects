# SPDX-License-Identifier: GPL-3.0-only
# The timeline, the graph editor and everything about layers.

fps = { $rate } qps

layers-count = { $n ->
        [one] { $n } camada
       *[other] { $n } camadas
    }

timeline-layer-name = Nome da camada
timeline-type = Tipo
timeline-search = Buscar camadas e propriedades
timeline-split-how = Selecione uma camada que cruze o quadro atual
timeline-snap-on = Encaixe ativado (segure a tecla principal para arrastar livremente)
timeline-snap-off = Encaixe desativado (segure a tecla principal para encaixar)
timeline-waveform = Forma de onda
timeline-work-area = Área de trabalho: arraste para definir o intervalo da visualização e da renderização
timeline-keyframes = { $n ->
        [one] um quadro-chave
       *[other] { $n } quadros-chave
    }
timeline-hide-shy = Ocultar camadas tímidas da lista
timeline-motion-blur = Desfoque de movimento, para as camadas em que está ativado
timeline-show-switches = Mostrar as opções das camadas
timeline-show-modes = Mostrar modos de mesclagem, foscos e camadas pai
timeline-show-times = Mostrar quanto tempo cada camada leva para ser desenhada
profile-ms = { $n } ms
profile-cpu = Preparação (decodificação, texto, caminhos): { $time }
profile-gpu = Desenho: { $time }
profile-total = Todas as camadas, nada do cache: { $time }
profile-error = Não medido: { $why }
a11y-layer-time = { $name }: { $time }
timeline-stopwatch = Animar: adicionar um quadro-chave aqui ou remover todos
timeline-graph-on = Mostrar o editor de gráficos
timeline-graph-off = Mostrar as barras das camadas

graph-value = Valor
graph-speed = Velocidade
graph-fit = Ajustar
graph-fit-tip = Ajustar a visualização aos quadros-chave selecionados, ou a todos
graph-auto-height = Altura automática
graph-auto-height-tip = Manter todas as curvas à vista (a rolagem move os valores, com Alt ela os amplia)
graph-empty = Selecione uma propriedade, ou uma camada com quadros-chave, para ver as curvas

null-default-name = Nulo { $n }

adjustment-default-name = Camada de ajuste { $n }

solid-default-name = Sólido { $n }
shape-default-name = Camada de forma { $n }
shape-numbered = { $name } { $n }
shape-group = Grupo
shape-rectangle = Retângulo
shape-ellipse = Elipse
shape-polygon = Polígono
shape-star = Estrela
shape-path = Caminho
shape-fill = Preenchimento
shape-stroke = Traçado
shape-visible = Visível
shape-corners = Forma
shape-paint = Pintura
shape-paint-color = Cor
shape-paint-linear = Gradiente linear
shape-paint-radial = Gradiente radial
shape-rule = Sobreposições
shape-rule-non-zero = Preenchidas
shape-rule-even-odd = Preenchidas alternadamente
shape-cap = Extremidades
shape-cap-butt = Retas
shape-cap-round = Redondas
shape-cap-square = Quadradas
shape-join = Cantos
shape-join-miter = Em ponta
shape-join-round = Redondos
shape-join-bevel = Chanfrados
shape-width = Largura
shape-width-even = Uniforme
shape-width-taper = Afilada
shape-width-wave = Em ondas
shape-width-both = Afilada e em ondas
shape-trim = Aparar caminhos
shape-trim-order = Caminhos
shape-trim-each = Cada um separadamente
shape-trim-row = Um depois do outro
shape-repeat = Repetidor
shape-copies = As cópias ficam
shape-copies-below = Abaixo do original
shape-copies-above = Acima do original
shape-merge = Mesclar caminhos
shape-merge-mode = Resultado
shape-merge-add = União
shape-merge-subtract = O primeiro sem os outros
shape-merge-intersect = Onde todos se sobrepõem
shape-merge-exclude = Onde não se sobrepõem
shape-merge-merge = Juntos como estão
shape-offset = Deslocar caminhos
shape-round-corners = Arredondar cantos
shape-zig-zag = Zigue-zague
shape-new-points = Novos pontos
shape-new-corner = Cantos
shape-new-smooth = Suaves
shape-pucker = Enrugar e inchar
shape-twist = Torcer
shape-wiggle-path = Balançar caminhos
shape-wiggle-transform = Balançar transformação

mask-name = Máscara
mask-new = Nova máscara
mask-mode = Modo da máscara
mask-inverted = Invertida
mask-none = Nenhum
mask-add = Adicionar
mask-subtract = Subtrair
mask-intersect = Interseção
mask-lighten = Clarear
mask-darken = Escurecer
mask-difference = Diferença

part-rename = Renomear
part-up = Mover para cima
part-down = Mover para baixo
part-top = Mover para o topo
part-bottom = Mover para o fundo
part-add = Adicionar
part-closed = Caminho fechado
part-corner = Canto
part-smooth = Suave
part-delete-vertices = Excluir vértices

layer-solid = Sólido
layer-footage = Gravação
layer-comp = Composição
layer-null = Nulo
layer-shape = Forma
layer-text = Texto
layer-camera = Câmera
layer-light = Luz
layer-model = Modelo 3D

switch-video = Vídeo
switch-sound = Som
switch-solo = Solo: só essas camadas são vistas e ouvidas
switch-shy = Tímida: o botão acima oculta essas camadas da lista
switch-collapse = Recolher: as camadas internas mantêm a qualidade e se mesclam com as de fora
switch-motion-blur = Desfoque de movimento
switch-adjustment = Camada de ajuste: altera o que está abaixo em vez de cobrir
switch-guide = Camada de guia: visível aqui, fora das exportações
switch-lock = Bloquear

stretch-title = Alongamento de tempo
stretch-factor = Fator de alongamento
stretch-length = dura { $n } s
stretch-hold = Fica no lugar
stretch-hold-start = O início da camada
stretch-hold-now = O quadro atual
stretch-hold-end = O fim da camada
stretch-ok = Alongar

precompose-default-name = Pré-comp { $n }
precompose-title = Pré-compor
precompose-what = O que vai para a nova composição
precompose-layers = As camadas com todas as configurações
precompose-layers-hint = Quadros-chave, modos e foscos vão junto. A nova composição tem o tamanho e a duração desta.
precompose-source = Somente a fonte
precompose-source-hint = Para uma camada: os quadros-chave e as configurações dela ficam aqui. A nova composição tem o tamanho e a duração da fonte.
precompose-open = Abrir a nova composição
precompose-ok = Pré-compor

marker-comment = Comentário
marker-length = Duração
marker-delete = Excluir marcador

column-none = Nenhum
column-blend = Modo de mesclagem
column-matte = Fosco de controle
column-parent = Pai
column-source = Substituir fonte

source-none = Nenhuma gravação ou composição para escolher

column-label = Rótulo

blend-preserve = Preservar a transparência subjacente
blend-preserve-tip = A camada só aparece onde as de baixo são opacas

matte-alpha = Alfa
matte-luma = Luma
matte-inverted = Invertido
matte-alpha-inverted = Alfa, invertido
matte-luma-inverted = Luma, invertido

label-none = Sem rótulo
label-red = Vermelho
label-orange = Laranja
label-yellow = Amarelo
label-green = Verde
label-teal = Turquesa
label-blue = Azul
label-purple = Roxo
label-pink = Rosa
label-select = Selecionar camadas com este rótulo

blend-normal = Normal
blend-dissolve = Dissolver
blend-dancing-dissolve = Dissolver dançante
blend-darken = Escurecer
blend-multiply = Multiplicar
blend-color-burn = Superexposição de cores
blend-classic-color-burn = Superexposição de cores clássica
blend-linear-burn = Superexposição linear
blend-darker-color = Cor mais escura
blend-add = Adicionar
blend-lighten = Clarear
blend-screen = Tela
blend-color-dodge = Subexposição de cores
blend-classic-color-dodge = Subexposição de cores clássica
blend-linear-dodge = Subexposição linear
blend-lighter-color = Cor mais clara
blend-overlay = Sobrepor
blend-soft-light = Luz suave
blend-hard-light = Luz direta
blend-linear-light = Luz linear
blend-vivid-light = Luz brilhante
blend-pin-light = Luz do pino
blend-hard-mix = Mistura sólida
blend-difference = Diferença
blend-classic-difference = Diferença clássica
blend-exclusion = Exclusão
blend-subtract = Subtrair
blend-divide = Dividir
blend-hue = Matiz
blend-saturation = Saturação
blend-color = Cor
blend-luminosity = Luminosidade
blend-stencil-alpha = Estêncil alfa
blend-stencil-luma = Estêncil luma
blend-silhouette-alpha = Silhueta alfa
blend-silhouette-luma = Silhueta luma
blend-alpha-add = Adicionar alfa
blend-luminescent-premul = Pré-multiplicação luminescente
prop-animators = Animadores
animator-add = Adicionar um animador
animator-name = Animador
animator-on = Ativado
animator-range = Intervalo
animator-wiggle = Tremor
animator-around = Gira em torno de
animator-per = Com base em
animator-letters = Letras
animator-letters-only = Letras sem espaços
animator-words = Palavras
animator-lines = Linhas
animator-shape = Forma
animator-square = Quadrado
animator-ramp-up = Subida
animator-ramp-down = Descida
animator-triangle = Triângulo
animator-round = Redonda
animator-smooth = Suave
animator-together = Com os de cima
animator-min = O menor
animator-max = O maior
animator-ends = Limites em
animator-percent = Porcentagem
animator-counted = Letras, palavras, linhas
animator-order = Ordem
animator-in-order = Como se lê
animator-by-lot = Aleatória
animator-directions = Direções
animator-apart = Cada uma por si
animator-alike = Iguais
animator-typewriter = Máquina de escrever
animator-fade-letters = Surgir por letras
animator-fade-words = Surgir por palavras
animator-fade-random = Surgir ao acaso
animator-rise-letters = Subir por letras
animator-rise-lines = Subir por linhas
animator-grow = Crescer
animator-spin-in = Entrar girando
animator-gather = Reunir
animator-wave = Onda
animator-shake = Tremer
prop-more-stroke = Traçado adicional
prop-range-start = Início
prop-range-end = Fim
prop-range-offset = Deslocamento
prop-range-from = Primeira
prop-range-to = Última
prop-range-shift = Deslocar em
prop-range-amount = Intensidade
prop-range-smoothness = Suavidade
prop-range-ease-high = Suavizar no alto
prop-range-ease-low = Suavizar embaixo
prop-wiggle-most = Máximo
prop-wiggle-least = Mínimo
