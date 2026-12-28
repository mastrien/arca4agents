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
  /// Aprovar leva a tarefa ao carrinho: falta conferir o limite depois.
  final bool entersCart;
  final String createdLabel;

  SuggestionView.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        taskId = j['task_id'],
        taskTitle = j['task_title'],
        agent = j['agent'],
        summary = j['summary'],
        reason = j['reason'],
        notes = j['notes'],
        entersCart = j['enters_cart'] ?? false,
        createdLabel = j['created_label'];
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
