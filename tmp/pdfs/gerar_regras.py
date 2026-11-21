from pathlib import Path
import math
from reportlab.pdfgen import canvas
from reportlab.platypus import SimpleDocTemplate, Paragraph, Spacer, Table, TableStyle, PageBreak, Flowable
from reportlab.lib.styles import getSampleStyleSheet, ParagraphStyle
from reportlab.lib import colors
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.lib.enums import TA_CENTER

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / 'output/pdf/maison-lumiere-regras-de-negocio.pdf'
OUT.parent.mkdir(parents=True, exist_ok=True)
for name, file in [('Body','arial.ttf'),('Bold','arialbd.ttf'),('Italic','ariali.ttf'),('Title','georgia.ttf')]:
    pdfmetrics.registerFont(TTFont(name, 'C:/Windows/Fonts/'+file))
INK=colors.HexColor('#23332F'); GREEN=colors.HexColor('#315F51'); GOLD=colors.HexColor('#B78A42')
PALE=colors.HexColor('#F0F5F2'); MUTED=colors.HexColor('#61716A'); LINE=colors.HexColor('#D9E2DD')
styles=getSampleStyleSheet()
styles.add(ParagraphStyle(name='BodyX',fontName='Body',fontSize=10,leading=14.8,textColor=INK,spaceAfter=9))
styles.add(ParagraphStyle(name='SmallX',fontName='Body',fontSize=8.7,leading=12,textColor=INK,spaceAfter=5))
styles.add(ParagraphStyle(name='H1X',fontName='Title',fontSize=25,leading=31,textColor=INK,spaceAfter=14))
styles.add(ParagraphStyle(name='H2X',fontName='Bold',fontSize=12,leading=17,textColor=GREEN,spaceBefore=11,spaceAfter=7))
styles.add(ParagraphStyle(name='Eyebrow',fontName='Bold',fontSize=9,leading=13,textColor=GREEN,spaceAfter=9))
styles.add(ParagraphStyle(name='THX',fontName='Bold',fontSize=9,leading=13,textColor=colors.white))
styles.add(ParagraphStyle(name='CaptionX',fontName='Italic',fontSize=8.5,leading=12,textColor=MUTED,spaceAfter=9))

story=[]
def p(t, style='BodyX'): return Paragraph(t,styles[style])
def text(t): story.append(p(t))
def h(t): story.append(p(t,'H2X'))
def rule(code,t): text('<b>'+code+'</b> · '+t)
def note(t):
    box=Table([[p(t,'SmallX')]],colWidths=[499])
    box.setStyle(TableStyle([('BACKGROUND',(0,0),(-1,-1),PALE),('BOX',(0,0),(-1,-1),0.6,LINE),('LEFTPADDING',(0,0),(-1,-1),12),('RIGHTPADDING',(0,0),(-1,-1),12),('TOPPADDING',(0,0),(-1,-1),10),('BOTTOMPADDING',(0,0),(-1,-1),8)]))
    story.extend([box,Spacer(1,10)])
def table(headers, rows, widths):
    data=[[p(s,'THX') for s in headers]]+[[p(s,'SmallX') for s in row] for row in rows]
    t=Table(data,colWidths=widths,repeatRows=1,hAlign='LEFT')
    t.setStyle(TableStyle([('BACKGROUND',(0,0),(-1,0),GREEN),('VALIGN',(0,0),(-1,-1),'TOP'),('LEFTPADDING',(0,0),(-1,-1),9),('RIGHTPADDING',(0,0),(-1,-1),9),('TOPPADDING',(0,0),(-1,-1),9),('BOTTOMPADDING',(0,0),(-1,-1),7),('LINEBELOW',(0,1),(-1,-1),0.4,LINE),('ROWBACKGROUNDS',(0,1),(-1,-1),[colors.white,PALE])]))
    story.extend([t,Spacer(1,10)])
def page(n,title,subtitle):
    if story: story.append(PageBreak())
    story.append(p(f'REGRAS DE NEGÓCIO  /  {n:02d}','Eyebrow'))
    story.append(p(title,'H1X'))
    text(subtitle)

page(1,'Maison Lumière','Documento para validação com o cliente · Versão 1.0 · 06 de novembro de 2026')
note('<b>Finalidade</b><br/>Validar como a Maison organiza alunos, responsáveis, vagas, matrículas, cobranças e benefícios. Este documento descreve o funcionamento do negócio e não representa aprovação das propostas ainda em aberto.')
h('Como ler este documento')
text('<b>Informado:</b> requisito apresentado pela Maison ou solicitado nesta conversa. <b>Proposta:</b> regra sugerida para tornar o fluxo completo, sujeita à aprovação. <b>A definir:</b> decisão que precisa ser tomada pelo cliente.')
h('Objetivo e abrangência')
text('Reunir o controle de alunos, matrículas, turmas e financeiro em um único aplicativo, com consulta das informações pelos alunos e responsáveis. Incluir contas familiares, promoções e recompensas por indicação.')
table(['Conceito','Significado no negócio'],[
('Aluno','Pessoa que frequenta as aulas e possui matrículas próprias.'),
('Responsável','Pessoa vinculada ao aluno para acompanhamento e, quando aplicável, aceite do contrato.'),
('Conta de Pagamento','Agrupa um ou mais alunos sob uma responsabilidade financeira e permite uma única cobrança.'),
('Plano e turma','O plano define modalidade, frequência e preço. A turma define professores, horários e vagas.'),
('Mensalidade','Valor individual devido por uma matrícula em determinado mês de referência, chamado competência.'),
('Cobrança e pagamento','Cobrança reúne valores a pagar. Pagamento registra um recebimento e os itens que ele quita.')
],[119,380])
h('Escopo de validação')
text('As regras estão organizadas em jornada de matrícula, vida acadêmica, financeiro, benefícios e consulta. Os diagramas mostram quem participa de cada atividade. As últimas páginas reúnem decisões pendentes e exemplos de aceite.')

page(2,'Matrícula e confirmação da vaga','O aluno ou responsável escolhe uma modalidade e uma turma, preenche a ficha, paga a matrícula e aceita o contrato.')
h('Regras informadas')
rule('MAT-01','A escolha deve permitir consultar dias, horários e disponibilidade de vagas antes da conclusão da matrícula.')
rule('MAT-02','A ficha cadastral identifica o aluno e seus responsáveis, quando houver.')
rule('MAT-03','A taxa de matrícula é de <b>R$ 50,00</b>. Ela é distinta da mensalidade e da aula experimental.')
rule('MAT-04','O fluxo de matrícula inclui pagamento da taxa, aceite do contrato e confirmação da vaga.')
h('Funcionamento proposto para validação')
rule('MAT-05 [Proposta]','A matrícula só será confirmada após o pagamento da taxa e o aceite do contrato, desde que exista vaga. O pagamento isolado não confirma a matrícula.')
rule('MAT-06 [Proposta]','O aceite guarda a versão do contrato, a pessoa que o aceitou e a data. Para menores, o aceite será realizado pelo responsável autorizado.')
rule('MAT-07 [Proposta]','A matrícula terá acompanhamento de suas pendências: dados cadastrais, taxa e contrato. Quando concluída, passa a ativa; o cancelamento encerra sua vigência.')
rule('MAT-08 [Proposta]','Antes de confirmar, a disponibilidade será conferida novamente. Duas solicitações não poderão ocupar a mesma última vaga.')
note('<b>A definir com a Maison</b><br/>Existe reserva de vaga antes da confirmação? Por quanto tempo? A taxa é cobrada por aluno, por modalidade ou por nova matrícula? Existe renovação, isenção ou devolução da taxa?')
h('Resultado esperado')
text('O aluno ou responsável recebe a confirmação com a modalidade, turma, dias e horários contratados. Pendências devem ficar visíveis para a administração até sua resolução.')

page(3,'Experimental, vagas e alterações','A trajetória do aluno precisa preservar o histórico de aulas, vínculos e mudanças de turma.')
h('Aula experimental')
rule('EXP-01 [Informado]','A aula experimental custa <b>R$ 30,00</b>. Ao efetivar a matrícula, esse valor é descontado da primeira mensalidade.')
rule('EXP-02 [Proposta]','Registrar aluno, turma, data da aula e pagamento. A presença será registrada para acompanhamento da conversão em matrícula.')
rule('EXP-03 [Proposta]','O crédito corresponde ao valor experimental efetivamente pago, pertence ao mesmo aluno e será utilizado uma única vez. Não abate a taxa de matrícula.')
rule('EXP-04 [A definir]','Validar prazo para conversão, exigência de presença, limite de experimentais por aluno e se o crédito vale apenas para a modalidade experimentada.')
h('Capacidade e situação do aluno')
rule('TUR-01 [Informado]','Cada turma possui modalidade, professores, dias, horários e controle de vagas. Uma modalidade pode ter vários professores e turmas.')
rule('TUR-02 [Proposta]','Matrículas ativas ocupam vagas. Reservas e aulas experimentais ocuparão vagas conforme política a aprovar. Cancelamentos e transferências liberam a vaga na data de efeito.')
rule('TUR-03 [Proposta]','O aluno será considerado ativo quando possuir ao menos uma matrícula ativa. Cancelar uma matrícula não encerra outras matrículas do mesmo aluno.')
h('Transferências e cancelamentos')
rule('ALT-01 [Informado]','A administração poderá transferir alunos entre turmas e cancelar matrículas.')
rule('ALT-02 [Proposta]','A transferência exige vaga no destino e registra turma anterior, nova turma e data de efeito. O cancelamento registra a data de encerramento e impede novas mensalidades posteriores a ela.')
rule('ALT-03 [Proposta]','Transferências e cancelamentos preservam o histórico. Cobranças já emitidas exigem ajuste explícito; valores em aberto não são perdoados automaticamente.')
note('<b>A definir</b> · Aviso prévio, reposições, trancamento, lista de espera, proporcionalidade, multas e devoluções não foram estabelecidos pela Maison.')

page(4,'Conta familiar e mensalidades','Cada aluno mantém suas matrículas, enquanto a Conta de Pagamento permite reunir valores em uma cobrança única.')
h('Contas de Pagamento')
rule('CTA-01 [Informado]','Uma conta poderá reunir vários alunos. Exemplo: uma mãe recebe uma única cobrança pelas mensalidades de suas duas filhas.')
rule('CTA-02 [Proposta]','O responsável financeiro pode ser diferente do responsável pelo acompanhamento do aluno. Alunos adultos podem ser responsáveis pela própria conta.')
rule('CTA-03 [Proposta]','Cada aluno terá uma Conta de Pagamento ativa. Mudanças de conta afetam cobranças futuras e preservam o responsável das cobranças já emitidas.')
h('Formação da cobrança')
rule('FIN-01 [Informado]','O valor mensal depende da modalidade e da frequência contratada. As cobranças serão geradas mensalmente e o responsável receberá aviso de vencimento.')
rule('FIN-02 [Proposta]','Cada matrícula gera uma mensalidade por competência. A cobrança da conta reúne os itens daquele mês, identificando aluno, modalidade, valor original, créditos, descontos e total.')
rule('FIN-03 [Proposta]','Não haverá duas mensalidades para a mesma matrícula e competência. Alterações de preço não modificarão cobranças já emitidas.')
rule('FIN-04 [Proposta]','Taxa de matrícula e aula experimental serão itens próprios, ainda que reunidos em uma cobrança. A cobrança não substituirá o detalhamento individual.')
rule('FIN-05 [Proposta]','Os itens terão situações como em aberto, parcialmente pago, quitado ou cancelado. O atraso será identificado a partir do vencimento e do saldo pendente.')
note('<b>A definir</b><br/>Dia de vencimento, antecipação dos avisos, canal de envio, cobrança proporcional no primeiro mês, juros, multa e condições de reajuste. Também validar como agrupar alunos com vencimentos diferentes.')
h('Acesso às aulas')
text('<b>Informado:</b> as mensalidades correspondem ao acesso às aulas contratadas. <b>A definir:</b> tolerância ao atraso e eventual bloqueio. A situação deve ser avaliada por matrícula; uma dívida não bloqueará outros alunos da conta sem política aprovada.')

page(5,'Promoções e indicações','Os benefícios devem mostrar quem os conquistou, onde foram aplicados e qual foi a redução concedida.')
h('Promoções')
rule('BEN-01 [Informado]','A Maison precisa cadastrar promoções e conceder descontos.')
rule('BEN-02 [Proposta]','Cada promoção define nome, período, público elegível, desconto fixo ou percentual e abrangência: matrícula individual ou Conta de Pagamento. Define também duração, limite e itens aos quais se aplica.')
rule('BEN-03 [Proposta]','Cada desconto identifica sua origem. O total de descontos e créditos não pode produzir item ou cobrança com valor negativo.')
h('Programa de indicação')
rule('IND-01 [Informado]','Registrar quem indicou um novo aluno e permitir recompensa ao alcançar uma meta. O exemplo apresentado foi um aluno indicar três amigos e ganhar desconto.')
rule('IND-02 [Proposta]','Vincular cada novo aluno a um único aluno indicador. Impedir autoindicação e duplicidade. A indicação poderá estar registrada, qualificada, recompensada ou invalidada.')
rule('IND-03 [Proposta]','Uma indicação se qualifica após o primeiro pagamento de mensalidade confirmado do indicado. Pagamento de experimental ou apenas da taxa de matrícula não será suficiente.')
rule('IND-04 [Proposta]','Ao atingir a meta, gerar um benefício identificado para o indicador. A mesma indicação não poderá ser reutilizada para outra recompensa do mesmo programa.')
rule('IND-05 [Proposta]','A recompensa será aplicada na próxima cobrança elegível da conta do indicador. O escopo individual ou familiar deverá ser definido na campanha.')
note('<b>Exemplo ilustrativo, ainda não aprovado</b><br/>Três amigos com a primeira mensalidade paga geram 20% de desconto, uma única vez, na próxima cobrança elegível. A meta de três veio do exemplo; o percentual de 20% é apenas uma sugestão.')
h('Decisões necessárias')
text('Validar se promoções podem se acumular, se o crédito experimental pode coexistir com descontos, o prazo do benefício e o tratamento de cancelamento ou devolução de um pagamento que qualificou uma indicação. Sugestão inicial: promoções não acumuláveis usam a mais vantajosa; o crédito experimental é tratado separadamente.')

page(6,'Pagamentos e cobrança familiar','A cobrança informa o que é devido. O pagamento informa o que foi recebido e quais itens foram quitados.')
h('Recebimento e conferência')
rule('PAG-01 [Informado]','Aceitar registro de pagamentos por Pix, cartão e dinheiro, com consulta de valores pagos e pendentes.')
rule('PAG-02 [Informado]','Comprovantes Pix devem permitir relacionar o pagamento ao aluno e manter sua situação financeira atualizada, incluindo pagamentos que cobrem vários alunos.')
rule('PAG-03 [Proposta]','Anexar o comprovante ao pagamento da conta e identificar cobrança, valor, data, pagador e transação, quando disponíveis. Dados reconhecidos serão apresentados para conferência.')
rule('PAG-04 [Proposta]','O comprovante recebido ficará aguardando conferência. A quitação ocorrerá após confirmação do recebimento. Um comprovante, isoladamente, não garante a entrada do valor.')
rule('PAG-05 [Proposta]','Verificar reutilização da identificação Pix e sinalizar suspeitas de duplicidade. Comprovantes rejeitados não quitam mensalidades.')
rule('PAG-06 [Proposta]','Permitir pagamentos parciais com distribuição explícita entre os itens. Correções, devoluções e estornos preservam o registro original e ajustam os saldos correspondentes.')
h('Exemplo: duas filhas, uma cobrança')
table(['Item da cobrança','Valor ilustrativo'],[
('Mensalidade de Ana - Ballet','R$ 150,00'),
('Crédito da aula experimental paga por Ana','- R$ 30,00'),
('Mensalidade de Clara - Jazz','R$ 180,00'),
('<b>Total a pagar pela conta da mãe</b>','<b>R$ 300,00</b>')
],[359,140])
text('Um Pix confirmado de R$ 300,00 quita R$ 120,00 de Ana e R$ 180,00 de Clara. O crédito de Ana fica registrado como utilizado. A taxa de matrícula não está incluída neste exemplo.')
note('<b>Pagamento parcial: proposta para aprovação</b><br/>Se forem recebidos R$ 120,00, a administração poderá destiná-los à mensalidade líquida de Ana. Clara continuará com R$ 180,00 pendentes. A autorização de acesso seguirá a política aprovada para cada matrícula.')

page(7,'Administração e área da família','A administração acompanha a escola; alunos e responsáveis consultam as informações que lhes dizem respeito.')
h('Controle administrativo informado')
table(['Atividade','Resultado esperado'],[
('Cadastros e turmas','Manter alunos, responsáveis, professores, modalidades, frequências, preços e horários; consultar vagas.'),
('Matrículas','Consultar ativos e inativos, confirmar matrículas, registrar contrato, transferir e cancelar.'),
('Financeiro','Consultar cobranças, registrar pagamentos, conferir comprovantes e identificar atrasos.'),
('Faturamento mensal','Consultar o movimento financeiro do mês e seus detalhes por conta, aluno e modalidade.')
],[135,364])
rule('ADM-01 [Proposta]','Apresentar separadamente valores cobrados no mês, recebimentos pela data de pagamento, descontos, devoluções e saldo em aberto. Não confundir valores ainda devidos com dinheiro recebido.')
h('Área do aluno e responsável informada')
text('Consultar dados da matrícula, modalidades contratadas, horários, mensalidades, vencimentos, comprovantes de pagamento e comunicados da Maison.')
rule('FAM-01 [Proposta]','O responsável autorizado poderá alternar entre os alunos vinculados e consultar suas informações. O responsável financeiro poderá consultar a cobrança consolidada e os pagamentos da conta.')
rule('FAM-02 [Proposta]','O aluno acessa suas próprias informações. O acesso financeiro de menores e de responsáveis não financeiros precisa de definição da Maison.')
rule('FAM-03 [Proposta]','A administração poderá publicar comunicados destinados à escola inteira ou a determinadas turmas. O público de cada comunicado deve ser identificado.')
note('<b>Limites a validar</b><br/>O cliente informou consulta na área da família. Envio de comprovantes pela própria família, atualização cadastral, matrícula por conta própria e pagamento por cartão nessa área são possibilidades que ainda precisam de aprovação.')
h('Participação dos professores')
text('O cadastro e a associação de professores a turmas estão previstos. Acesso próprio do professor, chamada, presença e avaliação dos alunos não foram solicitados no fluxo e não são assumidos neste documento.')

class UseCases(Flowable):
    def __init__(self,boundary,items,actor):
        Flowable.__init__(self); self.width=499; self.height=470
        self.boundary=boundary; self.items=items; self.actor=actor
    def draw(self):
        c=self.canv
        c.setStrokeColor(LINE); c.setFillColor(PALE)
        c.roundRect(151,9,345,450,9,stroke=1,fill=1)
        c.setFont('Bold',10); c.setFillColor(GREEN); c.drawCentredString(323,439,self.boundary)
        ax,ay=58,254
        c.setStrokeColor(INK); c.setLineWidth(1.2)
        c.circle(ax,ay+35,10,stroke=1,fill=0)
        c.line(ax,ay+25,ax,ay-7); c.line(ax-19,ay+12,ax+19,ay+12)
        c.line(ax,ay-7,ax-17,ay-31); c.line(ax,ay-7,ax+17,ay-31)
        c.setFillColor(INK); c.setFont('Bold',9)
        for i,line in enumerate(self.actor): c.drawCentredString(ax,ay-48-i*12,line)
        n=len(self.items)
        for i,label in enumerate(self.items):
            y=400-i*(350/max(n-1,1)); x=323
            c.setStrokeColor(colors.HexColor('#A8B9B0')); c.setLineWidth(.7)
            c.line(ax+23,ay+12,201,y)
            c.setFillColor(colors.white); c.setStrokeColor(GREEN)
            c.ellipse(201,y-21,445,y+21,stroke=1,fill=1)
            c.setFillColor(INK); c.setFont('Body',9)
            lines=label.split('|')
            for j,line in enumerate(lines): c.drawCentredString(x,y+(len(lines)-1)*5-j*11-3,line)

page(8,'Casos de uso: administração','Visão das atividades realizadas pela equipe da Maison. Cada elipse representa um objetivo do participante.')
story.append(UseCases('Maison Lumière - administração',[
    'Gerenciar alunos, responsáveis|e Contas de Pagamento',
    'Gerenciar planos, professores,|turmas e vagas',
    'Registrar experimental|e confirmar matrícula',
    'Gerenciar transferências|e cancelamentos',
    'Gerenciar promoções|e indicações',
    'Gerar cobranças|e avisos de vencimento',
    'Conferir comprovantes|e registrar pagamentos',
    'Consultar financeiro|e publicar comunicados'
],['Equipe','administrativa']))
story.append(p('Notação simplificada de casos de uso: participante fora do limite; atividades dentro; linhas indicam participação. Não representa uma sequência de etapas.','CaptionX'))
note('<b>Leitura do fluxo financeiro</b><br/>A cobrança reúne os itens da conta. A conferência de um recebimento identifica os itens quitados. Promoções, créditos e indicações seguem as regras e limites aprovados pela Maison.')

page(9,'Casos de uso: aluno e responsável','Visão de acompanhamento da família. A consulta fica limitada aos alunos e contas com vínculo autorizado.')
story.append(UseCases('Maison Lumière - área da família',[
    'Consultar dados|da matrícula',
    'Consultar modalidades|contratadas',
    'Consultar horários|das aulas',
    'Consultar mensalidades|e vencimentos',
    'Consultar cobrança familiar|e situação dos pagamentos',
    'Consultar comprovantes|de pagamento',
    'Ler comunicados|da Maison'
],['Aluno ou','responsável']))
story.append(p('As permissões dependem do vínculo: aluno, responsável pelo acompanhamento ou responsável financeiro. Nem todo participante terá acesso a todas as atividades.','CaptionX'))
note('<b>Atividades acompanhadas pela equipe</b><br/>Solicitar uma matrícula, realizar pagamentos e aceitar o contrato fazem parte da jornada do cliente. O formato de atendimento e de aceite será definido pela Maison; o diagrama não pressupõe que essas ações ocorram pela área da família.')

page(10,'Decisões para aprovação','Preencher as definições abaixo antes de considerar as regras propostas como aprovadas.')
table(['Tema','Decisão solicitada à Maison'],[
('D01 · Matrícula','A taxa de R$ 50 é por aluno ou por modalidade? Há renovação, isenção ou devolução?'),
('D02 · Vagas','Há reserva antes da confirmação? Qual o prazo? Experimentais ocupam a capacidade regular?'),
('D03 · Contrato','Quem pode aceitar? Qual conteúdo e versão serão adotados? Como registrar o aceite?'),
('D04 · Experimental','Qual o prazo de conversão? Exige presença? Quantos créditos são permitidos e em quais modalidades?'),
('D05 · Mensalidades','Quais preços por modalidade e frequência? Qual vencimento? Há proporcionalidade e reajuste?'),
('D06 · Conta familiar','Aprova uma conta ativa por aluno? Como tratar vencimentos diferentes e mudança do pagador?'),
('D07 · Avisos e atraso','Qual canal e antecedência dos avisos? Há juros, multa, tolerância ou restrição de acesso?'),
('D08 · Pagamentos','Aceita pagamento parcial? Quem escolhe os itens quitados? Como tratar excedentes e devoluções?'),
('D09 · Promoções','Quais públicos, itens, prazos e limites? Podem acumular entre si e com o crédito experimental?'),
('D10 · Indicações','Qual meta e desconto? O que qualifica o amigo? Benefício individual ou familiar? Qual prazo e repetição?'),
('D11 · Alterações','Quais efeitos de transferência e cancelamento sobre preços, mês corrente e valores já pagos?'),
('D12 · Permissões','O que cada responsável e aluno pode visualizar? Haverá envio de comprovantes pela família?')
],[117,382])
note('<b>Como registrar a validação</b><br/>Para cada tema, indicar: aprovado, aprovado com ajustes ou pendente. Registrar o texto acordado e o nome de quem aprovou. As regras marcadas como proposta permanecem pendentes até essa confirmação.')

page(11,'Cenários para validar com a Maison','Exemplos de comportamento esperado. Onde há regra proposta, o resultado depende de sua aprovação.')
table(['Cenário','Resultado a validar'],[
('1 · Matrícula concluída','Com ficha preenchida, taxa paga, contrato aceito e vaga disponível, a matrícula pode ser confirmada.'),
('2 · Última vaga','Duas solicitações para uma vaga não resultam em duas matrículas confirmadas.'),
('3 · Conversão da experimental','Aluno com experimental de R$ 30 paga recebe um único crédito de R$ 30 na primeira mensalidade, conforme elegibilidade aprovada.'),
('4 · Cobrança familiar','Duas filhas na mesma conta recebem uma cobrança com itens individualizados. Um pagamento integral quita os dois saldos.'),
('5 · Comprovante pendente','Receber ou reconhecer um comprovante não quita a cobrança antes da conferência do recebimento.'),
('6 · Pagamento parcial','O valor recebido quita apenas os itens definidos. Os demais mantêm saldo; o acesso segue a regra aprovada para cada matrícula.'),
('7 · Indicação premiada','Após a meta de indicações qualificadas, o indicador recebe o benefício acordado, sem reutilizar as mesmas indicações.'),
('8 · Transferência e cancelamento','A vaga e as cobranças futuras acompanham a data de efeito, preservando histórico e ajustes do mês corrente.'),
('9 · Consulta da família','O responsável consulta apenas alunos e contas autorizados; outra família não tem suas informações expostas.'),
('10 · Financeiro mensal','O relatório distingue o que foi cobrado, o que entrou, os descontos e os valores ainda pendentes.')
],[133,366])
h('Registro da validação')
text('Responsável pela validação: __________________________________________')
text('Data: ____ / ____ / ________      Situação: ______________________________')
text('Observações e ressalvas: _____________________________________________')
text('__________________________________________________________________')

def chrome(c,doc):
    c.saveState(); w,hp=doc.pagesize
    c.setStrokeColor(GOLD); c.setLineWidth(2); c.line(48,hp-35,w-48,hp-35)
    c.setFont('Bold',8); c.setFillColor(GREEN); c.drawString(48,hp-24,'MAISON LUMIÈRE')
    c.setFont('Body',8); c.setFillColor(MUTED); c.drawRightString(w-48,hp-24,'REGRAS DE NEGÓCIO · VALIDAÇÃO')
    c.setStrokeColor(LINE); c.setLineWidth(.5); c.line(48,41,w-48,41)
    c.setFont('Body',8); c.drawString(48,27,'Versão 1.0 · 06/11/2026 · Documento para discussão com o cliente')
    c.drawRightString(w-48,27,f'{doc.page} / 11'); c.restoreState()

doc=SimpleDocTemplate(str(OUT),pagesize=(595.276,841.89),rightMargin=48,leftMargin=48,topMargin=62,bottomMargin=56,title='Maison Lumière - Regras de negócio para validação',author='Maison Lumière',subject='Regras de matrícula, contas familiares, cobranças, promoções e indicações')
doc.build(story,onFirstPage=chrome,onLaterPages=chrome)
print(OUT)
