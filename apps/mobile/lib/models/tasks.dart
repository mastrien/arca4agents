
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
