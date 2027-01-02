# SPDX-License-Identifier: GPL-3.0-only
# Projects and compositions: settings, unsaved changes, earlier versions.

unsaved-title = Salvar as alterações em { $name }?
unsaved-body = Suas alterações serão perdidas se você não as salvar.
unsaved-save = Salvar
unsaved-discard = Não salvar

copy-name = { $name } (cópia)

in-use-title = { $name } está aberto em outra janela
in-use-body = Duas janelas sobrescreveriam o trabalho uma da outra. Você pode abrir uma cópia da última versão salva; o projeto em si fica como está.
in-use-copy = Abrir uma cópia

unsaved-found-title = Projetos que nunca foram salvos
unsaved-found-body = O programa fechou antes que estes projetos fossem salvos. Tudo o que foi feito neles está aqui.
unsaved-found-open = Abrir
unsaved-found-delete = Excluir
unsaved-found-sure = Excluir para sempre?
unsaved-found-later = Mais tarde

versions-title = Versões anteriores
versions-body = Uma versão abre como cópia, e o projeto fica como está. Salve a cópia onde quiser.
versions-none = Ainda não há nenhuma. Uma é guardada a cada salvamento e enquanto você trabalha.
versions-open = Abrir uma cópia

comp-title-new = Nova composição
comp-title-edit = Configurações da composição
comp-name = Nome
comp-size = Tamanho
comp-width = Largura
comp-height = Altura
comp-rate = Taxa de quadros
comp-duration = Duração
comp-frames = { $n ->
        [one] { $n } quadro
       *[other] { $n } quadros
    }
comp-background = Plano de fundo
comp-start = Primeiro quadro
comp-start-hint = horas:minutos:segundos:quadros
comp-blur = Desfoque de movimento
comp-blur-on = Desfocar as camadas em que ele está ativado
comp-blur-angle = Ângulo do obturador
comp-blur-phase = Fase do obturador
comp-blur-samples = Amostras, no mínimo

project-settings-title = Configurações do projeto
project-depth = Profundidade de cor
project-depth-8 = 8 bits
project-depth-16 = 16 bits
project-depth-32 = 32 bits
project-depth-8-note = Rápido e suficiente para a maioria dos trabalhos.
project-depth-8-managed = Grosseiro demais para luz linear: gradientes escuros mostrarão degraus. 16 bits é melhor.
project-depth-16-note = Gradientes e brilhos suaves. Ocupa o dobro da memória.
project-depth-32-note = Mantém o que é mais claro que o branco. Ocupa quatro vezes mais memória.
project-colour = Gerenciamento de cores
project-colour-manage = Gerenciar cores (ACES 2.0)
project-colour-space = Espaço de cor de trabalho
project-colour-on-note = Cada arquivo é convertido do próprio espaço de cor para este e, no fim, para o da tela. As cores das camadas são convertidas ao ativar ou desativar esta opção.
project-colour-off-note = As cores são mostradas como estão nos arquivos.
project-mixing = Mistura
project-mixing-linear = Misturar cores em luz linear
project-mixing-note = Transparência, brilhos e desfoque se misturam como a luz. Composições feitas sem isso terão outra aparência.
project-mixing-managed = Sempre é assim com o gerenciamento de cores.
comp-default-name = Composição { $n }

project-open-comp = Abrir
project-add-to-comp = Adicionar à composição
project-comp-from-footage = Nova composição a partir da gravação
project-rename = Renomear
project-add = Adicionar ao projeto
project-search = Buscar
project-search-clear = Limpar a busca
project-nothing-found = Nada encontrado
project-folder-name = Nova pasta
drawing-shape = Forma
drawing-clip = Recorte
drawing-picture = Imagem
drawing-pattern = Padrão
drawing-parts = partes
drawing-not-footage = este arquivo se torna uma composição com camadas e não pode ocupar o lugar de uma gravação; importe-o
drawing-missed-title = Nem tudo foi trazido
drawing-missed-body = As camadas aqui não comportam tudo o que o arquivo tem. O resto está na composição dele.
drawing-missed-times = { $n ->
        [one] Uma vez
       *[other] { $n } vezes
    }.
drawing-missed-at = Primeiro em “{ $name }”.
drawing-left-text = O texto chegou como contornos: camadas de texto o teriam disposto de outro modo
drawing-left-font = Falta uma fonte neste computador: o texto dela chegou como contornos em outra
drawing-left-picture = Imagens que não estão no arquivo ou não podem ser lidas ficaram de fora
drawing-left-pattern = O que é pintado com um padrão de partes demais ficou de fora
drawing-left-mask = Uma máscara não pôde ser mantida, então aparece o que ela escondia
drawing-left-filter = Filtros que nenhum efeito daqui consegue repetir ficaram de fora
drawing-left-light = No arquivo algumas cores se misturam como luz e aqui do modo habitual, por isso diferem um pouco
drawing-left-group-opacity = Um grupo transparente virou várias camadas, cada uma transparente por si
drawing-left-group-blend = Um grupo com modo de mesclagem virou várias camadas, cada uma mesclada por si
drawing-left-isolation = O que era mesclado só dentro do seu grupo agora também é mesclado com o que está sob o grupo
drawing-left-focal-point = Um gradiente radial com a luz fora do centro agora começa no centro
drawing-left-spread = Um gradiente que se repete agora continua na sua última cor
drawing-left-stretched-line = Um gradiente oval em um traçado agora é redondo
drawing-left-dashes = De traços de vários comprimentos, só o primeiro traço e o primeiro vão se repetem
drawing-left-clip = Não foi possível manter um recorte, então aparece o que ele cortava
drawing-left-pages = Só veio a primeira página
drawing-left-shading = Um gradiente de um tipo que as formas não têm aqui veio como imagem
drawing-left-knockout = O que recortava, dentro de um grupo, o que estava embaixo agora fica por cima
drawing-left-adjustment = As camadas que mudam as cores das que estão abaixo foram omitidas
drawing-left-style = Os estilos de camada, como sombras e traçados, foram omitidos
drawing-left-range = Algo que só aparecia sobre partes escuras ou claras agora aparece em toda parte
drawing-left-through = Um grupo cujas camadas se mesclavam com o que está abaixo agora é mesclado por inteiro
drawing-left-inside = O preenchimento de uma camada foi atenuado de um modo que o modo de mesclagem dela mostra diferente aqui
drawing-left-lettering = O texto veio como imagem: uma camada de texto o teria composto de outro jeito
drawing-left-typeface = Uma fonte não está neste computador: o texto dela veio como imagem
drawing-left-painted = Uma forma ou um preenchimento de mais de uma cor veio como imagem
drawing-left-unpainted = Um preenchimento do qual o arquivo não tem pixels foi omitido
drawing-left-unknown = O que não é lido aqui, como uma câmera ou um som, ficou de fora
drawing-left-expression = Os valores calculados por expressões têm apenas seus quadros-chave
drawing-left-animator = O texto que se move letra por letra ou ao longo de um caminho chegou como texto simples
drawing-left-depth = As camadas giradas no espaço estão planas
drawing-left-skew = As camadas inclinadas estão retas
drawing-left-paint-blend = Preenchimentos e traços com modo de mesclagem próprio ficam simplesmente sobre os outros
drawing-left-other-font = Falta uma fonte neste computador: o texto dela está composto em outra
lottie-lost-title = A animação não contém tudo
lottie-lost-body = O formato não tem lugar para parte da composição. O resto está no arquivo.
lottie-lost-expression = As expressões que não puderam ser calculadas têm apenas seus quadros-chave
lottie-lost-space = Câmeras, luzes e modelos ficaram de fora, e as camadas no espaço estão planas
lottie-lost-film = Filmes e sequências de imagens ficaram de fora
lottie-lost-picture = Imagens que não podem ser lidas, ou que os players não mostram, ficaram de fora
lottie-lost-sound = O som ficou de fora
lottie-lost-effect = Os efeitos que os players não desenham ficaram de fora
lottie-lost-adjustment = As camadas de ajuste ficaram de fora
lottie-lost-blending = Os modos de mesclagem que o formato não tem viraram normais
lottie-lost-feather = As bordas suaves das máscaras ficaram duras
lottie-lost-mask-mode = As máscaras unidas de um modo que o formato não tem são somadas
lottie-lost-motion-blur = O desfoque de movimento ficou de fora
lottie-lost-emoji = Letras que são imagens, como emojis, ficaram de fora
lottie-lost-forms = Algo muda de forma com frequência demais: nem todo quadro tem a sua
project-sequences-title = Imagens numeradas
project-sequences-body = { $n ->
        [one] Estas imagens parecem os quadros de um vídeo.
       *[other] Estas imagens parecem os quadros de { $n } vídeos.
    }
project-sequences-more = e mais { $n }
project-sequences-join = { $n ->
        [one] Importar como sequência
       *[other] Importar como sequências
    }
project-sequences-separate = Como imagens separadas
project-delete-title = Excluir { $n ->
        [one] { $n } item
       *[other] { $n } itens
    }?
project-delete-body = { $n ->
        [one] { $n } camada mostra o que você está excluindo e também será excluída.
       *[other] { $n } camadas mostram o que você está excluindo e também serão excluídas.
    } Desfazer traz tudo de volta.
project-delete-all = Excluir tudo

project-missing = { $n ->
        [one] { $n } arquivo ausente
       *[other] { $n } arquivos ausentes
    }
project-missing-find = Localizar…
project-fonts-missing = { $n ->
        [one] { $n } fonte ausente
       *[other] { $n } fontes ausentes
    }
project-fonts-show = Mostrar
project-file-missing = ausente
project-proxy = proxy
project-proxy-off = Usar o original

footage-title = Configurações da gravação
footage-many = { $n } arquivos
footage-many-hint = Só o que você mudar aqui vale para todos
footage-rate-file = Do arquivo ({ $rate })
footage-rate-set = Definir
footage-loops = Vezes a reproduzir
footage-sounds = Faixas de som
footage-sound-track = Faixa { $n }
footage-sound-mono = mono
footage-sound-stereo = estéreo
footage-sound-channels = { $n } canais
footage-sound-unreadable = não pode ser lida
footage-sounds-heard = Faixas ouvidas: { $n } de { $all }
footage-layer = Camada do arquivo
footage-layer-usual = A imagem habitual
footage-alpha = Transparência
footage-alpha-straight = Direta
footage-alpha-premultiplied = Pré-multiplicada
footage-alpha-ignore = Ignorar
footage-fields = Vídeo entrelaçado
footage-fields-off = Não
footage-fields-upper = Campo superior primeiro
footage-fields-lower = Campo inferior primeiro
footage-film = Filme no vídeo (pulldown)
footage-film-off = Deixar como está
footage-film-from = Remover, começa no quadro { $n }
footage-pixels = Forma do pixel
footage-pixels-square = Quadrado
footage-pixels-ntsc = NTSC
footage-pixels-ntsc-wide = NTSC largo
footage-pixels-pal = PAL
footage-pixels-pal-wide = PAL largo
footage-pixels-hdv = HDV 1080
footage-pixels-dvcpro = DVCPRO HD 1080
footage-pixels-anamorphic = Anamórfico
footage-colour = Espaço de cor
footage-colour-project = Como o projeto
footage-proxy = Proxy
footage-proxy-none = Uma cópia mais leve para trabalhar. Nenhuma foi escolhida
footage-proxy-choose = Escolher…
footage-proxy-remove = Remover
