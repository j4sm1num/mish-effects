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
comp-blur-samples = Amostras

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
footage-alpha = Transparência
footage-alpha-straight = Direta
footage-alpha-premultiplied = Pré-multiplicada
footage-alpha-ignore = Ignorar
footage-fields = Vídeo entrelaçado
footage-fields-off = Não
footage-fields-upper = Campo superior primeiro
footage-fields-lower = Campo inferior primeiro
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
