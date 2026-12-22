// Modelos do JSON devolvido por `arca_core::api` (ver rust/src/api/arca.rs).

class TaskView {
  final int id;
  final String title;
  final String status; // SHELF, CART, DONE
  final bool daily;
  final String? dueDate;
  final String? dueLabel;
  final String? dueState; // overdue, today, upcoming
  final String? project;
  final String? agent;
  final List<String> workingAgents;
  final String? doneTime;
  final int streak;
  final int? repeatEveryDays;
  final String? repeatAnchor;
  final String? repeatLabel;
  /// "há 10 dias"; nulo nas concluídas, diárias e periódicas.
  final String? ageLabel;
  /// "há 6 dias no carrinho", só nas que passaram do tempo de vida.
  final String? expiredLabel;
  /// Entrada no carrinho, para o "Desfazer" devolver a tarefa como estava.
  final String? cartedAt;
  final String? nextRepeatDate;
  final String? notes;
  /// Tarefas que bloqueiam esta, inclusive as já concluídas.
  final List<Blocker> blockers;
  /// "bloqueada por #12", só nas não concluídas com algum bloqueio aberto.
  final String? blockedLabel;

  TaskView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        title = j['title'],
        status = j['status'],
        daily = j['daily'],
        dueDate = j['due_date'],
        dueLabel = j['due_label'],
        dueState = j['due_state'],
        project = j['project'],
        agent = j['agent'],
        workingAgents = List<String>.from(j['working_agents']),
        doneTime = j['done_time'],
        streak = (j['streak'] as num?)?.toInt() ?? 0,
        repeatEveryDays = (j['repeat_every_days'] as num?)?.toInt(),
        repeatAnchor = j['repeat_anchor'],
        repeatLabel = j['repeat_label'],
        ageLabel = j['age_label'],
        expiredLabel = j['expired_label'],
        cartedAt = j['carted_at'],
        nextRepeatDate = j['next_repeat_date'],
        notes = j['notes'],
        blockers = [for (final b in j['blockers'] as List? ?? const []) Blocker.fromJson(b)],
        blockedLabel = j['blocked_label'];
}

/// Uma tarefa que bloqueia, ou pode bloquear, outra.
class Blocker {
  final int id;
  final String title;
  final bool done;
  final String? project;

  Blocker.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        title = j['title'],
        done = j['done'] ?? false,
        project = j['project'];
}

/// Mensagem para colar num agente com as tarefas escolhidas: uma linha por tarefa, com o id do
/// Arca (que o agente usa nas ferramentas do MCP), projeto, prazo e onde a tarefa está.
String tasksMessage(List<TaskView> tasks) {
  if (tasks.isEmpty) return '';
  String place(String status) => switch (status) { 'CART' => 'carrinho', 'SHELF' => 'estante', _ => 'concluída' };
  final lines = [
    for (final t in tasks)
      [
        '- #${t.id} ${t.title}',
        if (t.project != null) 'projeto ${t.project}',
        if (t.dueDate != null) 'prazo ${t.dueDate}${t.dueLabel == null ? '' : ' (${t.dueLabel})'}',
        if (t.daily) 'diária',
        if (!t.daily && t.repeatLabel != null) t.repeatLabel!,
        place(t.status),
      ].join(' · '),
  ];
  final header = tasks.length == 1 ? 'Tarefa do Arca:' : 'Tarefas do Arca (${tasks.length}):';
  return [
    header,
    ...lines,
    '',
    'Os números (#) são os ids no Arca; use-os nas ferramentas do MCP arca (ex.: set_working_task, done_task).',
  ].join('\n');
}

class SessionView {
  final String sessionId;
  final String agent;
  final String? project;
  final String activity; // working, possibly_stopped, waiting, ended
  final String activityLabel;
  final String lastSeenLabel;
  final int? taskId;
  final String? taskTitle;
  /// Dica de onde a sessão veio, só quando ela não tem projeto.
  final String? origin;
  /// Link da sessão no controle remoto nativo do agente (Remote Control do Claude Code).
  final String? remoteUrl;
  /// Verdadeiro se a sessão teve sinal há menos de 7 dias (visível por padrão em "Agentes").
  final bool isRecent;

  SessionView.fromJson(Map<String, dynamic> j)
      : sessionId = j['session_id'],
        agent = j['agent'],
        project = j['project'],
        activity = j['activity'],
        activityLabel = j['activity_label'],
        lastSeenLabel = j['last_seen_label'],
        taskId = j['task_id'],
        taskTitle = j['task_title'],
        origin = j['origin'],
        remoteUrl = j['remote_url'],
        isRecent = j['is_recent'] ?? true;

  /// Projeto, ou a origem quando não há projeto.
  String get place => project ?? origin ?? 'sem projeto';
}

class SuggestionView {
  final int id;
  final int taskId;
  final String taskTitle;
  final String agent;
  final String summary;
  final String? reason;
  /// Notas propostas, inteiras: precisam aparecer antes de aprovar.
  final String? notes;
  final String createdLabel;

  SuggestionView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        taskId = j['task_id'],
        taskTitle = j['task_title'],
        agent = j['agent'],
        summary = j['summary'],
        reason = j['reason'],
        notes = j['notes'],
        createdLabel = j['created_label'];
}

class ProjectView {
  final int id;
  final String name;
  final String policy; // NONE, OWN, ALL
  final int shelf, cart, done;
  /// Silenciado: fora dos seletores e filtros, mas segue no histórico e nas estatísticas.
  final bool muted;
  /// Privado: completamente invisível e inacessível via MCP.
  final bool private;

  ProjectView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        name = j['name'],
        policy = j['policy'],
        shelf = j['shelf'],
        cart = j['cart'],
        done = j['done'],
        muted = j['muted'] ?? false,
        private = j['private'] ?? false;
}

/// Projetos que aparecem para escolher: os não silenciados, mais `keep` (o já escolhido).
List<ProjectView> selectableProjects(List<ProjectView> projects, [String? keep]) =>
    projects.where((p) => !p.muted || (keep != null && keep.isNotEmpty && p.name == keep)).toList();

class UpcomingItemView {
  final int id;
  final String kind; // 'event' | 'task' | 'birthday'
  final String title;
  final String date;
  final String dateLabel;
  final int daysUntil;
  final String dueLabel;
  final String dueState; // 'overdue' | 'today' | 'upcoming'
  final String? project;
  final String? group;
  final String? note;
  final String? taskStatus;
  final int? turningAge;

  UpcomingItemView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        kind = j['kind'],
        title = j['title'],
        date = j['date'],
        dateLabel = j['date_label'],
        daysUntil = j['days_until'],
        dueLabel = j['due_label'],
        dueState = j['due_state'],
        project = j['project'],
        group = j['group'],
        note = j['note'],
        taskStatus = j['task_status'],
        turningAge = j['turning_age'];
}

class BirthdayView {
  final int id;
  final String name;
  final String group;
  final int month, day;
  final int? year;
  final String? note;
  final String dateLabel;
  final String nextDate;
  final int daysUntil;
  final String dueLabel;
  final String dueState;
  final int? turningAge;

  BirthdayView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        name = j['name'],
        group = j['group'],
        month = j['month'],
        day = j['day'],
        year = j['year'],
        note = j['note'],
        dateLabel = j['date_label'],
        nextDate = j['next_date'],
        daysUntil = j['days_until'],
        dueLabel = j['due_label'],
        dueState = j['due_state'],
        turningAge = j['turning_age'];
}

class DatesOverview {
  final String today;
  final List<UpcomingItemView> upcoming;
  final List<BirthdayView> birthdays;

  DatesOverview.fromJson(Map<String, dynamic> j)
      : today = j['today'],
        upcoming = _list(j['upcoming'], UpcomingItemView.fromJson),
        birthdays = _list(j['birthdays'], BirthdayView.fromJson);
}

class Board {
  final String today; // AAAA-MM-DD
  final List<TaskView> shelf, cart, done;
  final List<SessionView> sessions;
  final List<SuggestionView> suggestions;
  final List<DecisionSummaryView> pendingDecisions;
  final List<ProjectView> projects;
  final List<UpcomingItemView> upcomingSoon;
  final int windowMinutes;
  final bool privateDefault;
  /// Ordem da estante e do carrinho neste aparelho: oldest, newest ou due.
  final String taskSort;
  /// Tarefas do usuário no carrinho inteiro, sem diárias nem periódicas; não segue o filtro.
  final int cartCount;
  final int? cartLimit;
  /// Dias que uma tarefa pode ficar no carrinho.
  final int? cartLifetime;
  final bool cartAutoReturn;
  /// Tarefas do aviso de revisão da estante; zero esconde o aviso.
  final int reviewCount;
  final int reviewWeeks;

  Board.fromJson(Map<String, dynamic> j)
      : today = j['today'],
        shelf = _list(j['shelf'], TaskView.fromJson),
        cart = _list(j['cart'], TaskView.fromJson),
        done = _list(j['done'], TaskView.fromJson),
        sessions = _list(j['sessions'], SessionView.fromJson),
        suggestions = _list(j['suggestions'], SuggestionView.fromJson),
        pendingDecisions = j['pending_decisions'] == null
            ? const []
            : _list(j['pending_decisions'], DecisionSummaryView.fromJson),
        projects = _list(j['projects'], ProjectView.fromJson),
        upcomingSoon = j['upcoming_soon'] == null ? const [] : _list(j['upcoming_soon'], UpcomingItemView.fromJson),
        windowMinutes = j['window_minutes'] ?? 10,
        privateDefault = j['private_default'] ?? false,
        taskSort = j['task_sort'] ?? 'oldest',
        cartCount = j['cart_count'] ?? 0,
        cartLimit = j['cart_limit'],
        cartLifetime = j['cart_lifetime'],
        cartAutoReturn = j['cart_auto_return'] ?? false,
        reviewCount = j['review_count'] ?? 0,
        reviewWeeks = j['review_weeks'] ?? 4;

  bool get cartOverLimit => cartLimit != null && cartCount > cartLimit!;

  List<TaskView> tasks(String status) => switch (status) { 'SHELF' => shelf, 'CART' => cart, _ => done };
}

/// Uma tarefa da revisão da estante.
class ReviewItem {
  final TaskView task;
  /// "sem mudança há 6 semanas".
  final String idleLabel;

  ReviewItem.fromJson(Map<String, dynamic> j)
      : task = TaskView.fromJson(j['task']),
        idleLabel = j['idle_label'];
}

/// Carrinho acima do limite, com a tarefa sugerida para voltar à estante.
class CartOverflow {
  final String message;
  final int taskId;
  final String taskTitle;

  CartOverflow.fromJson(Map<String, dynamic> j)
      : message = j['message'],
        taskId = j['task_id'],
        taskTitle = j['task_title'];
}

class DecisionOption {
  final String id;
  final String label;
  final String? description;
  final bool recommended;

  DecisionOption.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        label = j['label'],
        description = j['description'],
        recommended = j['recommended'] ?? false;
}

class DecisionAttachmentView {
  final int id;
  final String kind; // 'MERMAID' | 'IMAGE'
  final String? label;
  final String? mimeType;
  final String? contentText;
  final String? dataBase64;

  DecisionAttachmentView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        kind = j['kind'],
        label = j['label'],
        mimeType = j['mime_type'],
        contentText = j['content_text'],
        dataBase64 = j['data_base64'];
}

class DecisionSummaryView {
  final int id;
  final String title;
  final String kind; // 'ALTERNATIVES' | 'APPROVAL'
  final bool allowMultiple;
  final String state; // 'PENDING' | 'DECIDED' | 'CANCELLED'
  final String? project;
  final int? taskId;
  final String? taskTitle;
  final String? agent;
  final String createdBy;
  final String createdLabel;
  final String? decidedLabel;
  final int attachmentCount;
  final bool hasMermaid;
  final bool hasImage;
  final bool? approved;
  final int selectedCount;
  final bool hasNotes;

  DecisionSummaryView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        title = j['title'],
        kind = j['kind'],
        allowMultiple = j['allow_multiple'] ?? false,
        state = j['state'],
        project = j['project'],
        taskId = j['task_id'],
        taskTitle = j['task_title'],
        agent = j['agent'],
        createdBy = j['created_by'],
        createdLabel = j['created_label'],
        decidedLabel = j['decided_label'],
        attachmentCount = (j['attachment_count'] as num?)?.toInt() ?? 0,
        hasMermaid = j['has_mermaid'] ?? false,
        hasImage = j['has_image'] ?? false,
        approved = j['approved'],
        selectedCount = (j['selected_count'] as num?)?.toInt() ?? 0,
        hasNotes = j['has_notes'] ?? false;
}

class DecisionView {
  final int id;
  final String title;
  final String? context;
  final String kind;
  final bool allowMultiple;
  final List<DecisionOption> options;
  final String state;
  final List<String> selectedOptions;
  final bool? approved;
  final String? notes;
  final String? project;
  final int? taskId;
  final String? taskTitle;
  final String? agent;
  final String createdBy;
  final String createdLabel;
  final String? decidedLabel;
  final List<DecisionAttachmentView> attachments;

  DecisionView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        title = j['title'],
        context = j['context'],
        kind = j['kind'],
        allowMultiple = j['allow_multiple'] ?? false,
        options = _list(j['options'] ?? const [], DecisionOption.fromJson),
        state = j['state'],
        selectedOptions = (j['selected_options'] as List? ?? const []).map((e) => '$e').toList(),
        approved = j['approved'],
        notes = j['notes'],
        project = j['project'],
        taskId = j['task_id'],
        taskTitle = j['task_title'],
        agent = j['agent'],
        createdBy = j['created_by'],
        createdLabel = j['created_label'],
        decidedLabel = j['decided_label'],
        attachments = _list(j['attachments'] ?? const [], DecisionAttachmentView.fromJson);
}

class HistoryView {
  final String title;
  final bool daily;
  final String date;
  final String? project;
  final String? agent;
  final int? repeatEveryDays;
  final String? notes;

  HistoryView.fromJson(Map<String, dynamic> j)
      : title = j['title'],
        daily = j['daily'],
        date = j['date'],
        project = j['project'],
        agent = j['agent'],
        repeatEveryDays = (j['repeat_every_days'] as num?)?.toInt(),
        notes = j['notes'];
}

class ChangelogItem {
  final String? lead;
  final String text;

  const ChangelogItem({this.lead, required this.text});

  ChangelogItem.fromJson(Map<String, dynamic> j)
      : lead = j['lead'],
        text = j['text'];
}

class ReleaseEntry {
  final String version;
  final String label;
  final String? date;
  final bool unreleased;
  final List<ChangelogItem> items;

  const ReleaseEntry({
    required this.version,
    required this.label,
    this.date,
    required this.unreleased,
    required this.items,
  });

  ReleaseEntry.fromJson(Map<String, dynamic> j)
      : version = j['version'],
        label = j['label'],
        date = j['date'],
        unreleased = j['unreleased'],
        items = _list(j['items'], ChangelogItem.fromJson);
}

class ChangelogView {
  final String currentVersion;
  final String? seenVersion;
  final bool hasUnread;
  final List<ReleaseEntry> releases;

  const ChangelogView({
    required this.currentVersion,
    this.seenVersion,
    required this.hasUnread,
    required this.releases,
  });

  ChangelogView.fromJson(Map<String, dynamic> j)
      : currentVersion = j['current_version'],
        seenVersion = j['seen_version'],
        hasUnread = j['has_unread'],
        releases = _list(j['releases'], ReleaseEntry.fromJson);
}

/// Tamanho da estante e do carrinho no fim de um dia; um dia ausente repete o anterior.
class StatusSnapshot {
  final String date;
  final int shelf, cart;

  StatusSnapshot.fromJson(Map<String, dynamic> j)
      : date = j['date'],
        shelf = j['shelf'],
        cart = j['cart'];
}

/// Tempo dos agentes num projeto, por semana ou no total. Os rótulos já vêm prontos do núcleo.
class AgentTimeCell {
  final double workedHours, waitedHours;
  final String workedLabel, waitedLabel;
  final String? medianWaitLabel;
  final int decisions;

  AgentTimeCell.fromJson(Map<String, dynamic> j)
      : workedHours = (j['worked_hours'] as num).toDouble(),
        waitedHours = (j['waited_hours'] as num).toDouble(),
        workedLabel = j['worked_label'],
        waitedLabel = j['waited_label'],
        medianWaitLabel = j['median_wait_label'],
        decisions = j['decisions'];
}

class AgentTimeSeries {
  final String label;
  final List<AgentTimeCell> weeks;
  final AgentTimeCell total;

  AgentTimeSeries.fromJson(Map<String, dynamic> j)
      : label = j['label'],
        weeks = [for (final w in j['weeks'] as List) AgentTimeCell.fromJson(w)],
        total = AgentTimeCell.fromJson(j['total']);
}

class AgentTime {
  /// Primeiro dia com registro (AAAA-MM-DD).
  final String? since;

  /// Segundas-feiras (AAAA-MM-DD), da mais antiga para a atual.
  final List<String> weeks;
  final AgentTimeSeries all;
  final List<AgentTimeSeries> projects;

  AgentTime.fromJson(Map<String, dynamic> j)
      : since = j['since'],
        weeks = List<String>.from(j['weeks']),
        all = AgentTimeSeries.fromJson(j['all']),
        projects = [for (final p in j['projects'] as List) AgentTimeSeries.fromJson(p)];
}

/// Leitura de cota de um agente (horários locais AAAA-MM-DD HH:MM:SS), vinda do PC.
class UsageSample {
  final String agent, windowKey, sampledAt;
  final double usedPercent;
  final int? windowMinutes;
  final String? resetsAt;

  UsageSample.fromJson(Map<String, dynamic> j)
      : agent = j['agent'],
        windowKey = j['window_key'],
        usedPercent = (j['used_percent'] as num).toDouble(),
        windowMinutes = j['window_minutes'],
        resetsAt = j['resets_at'],
        sampledAt = j['sampled_at'];
}

class Peer {
  final String device;
  final String name;
  final String url;
  final String? lastSyncedAt;

  Peer.fromJson(Map<String, dynamic> j)
      : device = j['device'],
        name = j['name'],
        url = j['url'],
        lastSyncedAt = j['last_synced_at'];

  String get primaryUrl => url.split(' ').first;

  /// "há 3 min", a partir de `last_synced_at` (hora local, "AAAA-MM-DD HH:MM:SS").
  String get lastSyncedLabel {
    final at = DateTime.tryParse(lastSyncedAt?.replaceFirst(' ', 'T') ?? '');
    if (at == null) return 'nunca sincronizado';
    final minutes = DateTime.now().difference(at).inMinutes;
    if (minutes < 1) return 'sincronizado agora';
    if (minutes < 60) return 'sincronizado há $minutes min';
    if (minutes < 60 * 24) return 'sincronizado há ${minutes ~/ 60} h';
    return 'sincronizado há ${minutes ~/ (60 * 24)} dias';
  }
}

List<T> _list<T>(dynamic raw, T Function(Map<String, dynamic>) parse) =>
    (raw as List).map((e) => parse(e as Map<String, dynamic>)).toList();
