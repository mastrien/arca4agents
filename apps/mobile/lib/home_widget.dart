import 'dart:convert';

import 'package:flutter/services.dart';

import 'models.dart';

const MethodChannel defaultHomeWidgetChannel = MethodChannel('com.mastrien.arca4agents/widgets');

const int maxWidgetCartTasks = 5;
const int maxWidgetSessions = 3;

String _hhmm(DateTime dt) =>
    '${dt.hour.toString().padLeft(2, '0')}:${dt.minute.toString().padLeft(2, '0')}';

String _buildAttentionText(List<SessionView> waiting, int pendingSuggestions, int pendingDecisions) {
  final parts = <String>[];
  if (waiting.length == 1) {
    parts.add('${waiting.first.agent} esperando você');
  } else if (waiting.length > 1) {
    parts.add('${waiting.length} agentes esperando você');
  }
  if (pendingDecisions == 1) {
    parts.add('1 decisão pendente');
  } else if (pendingDecisions > 1) {
    parts.add('$pendingDecisions decisões pendentes');
  }
  if (pendingSuggestions == 1) {
    parts.add('1 sugestão pendente');
  } else if (pendingSuggestions > 1) {
    parts.add('$pendingSuggestions sugestões pendentes');
  }
  return parts.join(' · ');
}

/// Constrói o snapshot JSON consumido pelos widgets da tela inicial do Android.
Map<String, dynamic> buildWidgetSnapshot(Board board, {DateTime? now}) {
  final recentSessions = board.sessions.where((s) => s.isRecent).toList();
  final waiting = recentSessions.where((s) => s.activity == 'waiting').toList();
  final pendingSuggestions = board.suggestions.length;
  final pendingDecisions = board.pendingDecisions.length;

  final cartTasks = board.cart.take(maxWidgetCartTasks).map((t) => {
        'id': t.id,
        'title': t.title,
        'daily': t.daily,
        'streak': t.streak,
        'dueLabel': t.dueLabel,
        'dueState': t.dueState,
        'repeatLabel': t.repeatLabel,
        'project': t.project,
      }).toList();

  final sessions = recentSessions.take(maxWidgetSessions).map((s) => {
        'agent': s.agent,
        'place': s.place,
        'activity': s.activity,
        'activityLabel': s.activityLabel,
        'lastSeenLabel': s.lastSeenLabel,
      }).toList();

  return {
    'updatedAt': _hhmm(now ?? DateTime.now()),
    'cartCount': board.cart.length,
    'shelfCount': board.shelf.length,
    'doneCount': board.done.length,
    'upcomingSoonCount': board.upcomingSoon.length,
    'pendingSuggestionsCount': pendingSuggestions,
    'pendingDecisionsCount': pendingDecisions,
    'waitingAgentsCount': waiting.length,
    'recentSessionsCount': recentSessions.length,
    'attentionText': _buildAttentionText(waiting, pendingSuggestions, pendingDecisions),
    'cartTasks': cartTasks,
    'sessions': sessions,
  };
}

/// Ponte com os widgets nativos Android (`AppWidgetProvider`s) via `MethodChannel`.
class HomeWidgetBridge {
  final MethodChannel channel;
  void Function(String route)? _routeHandler;

  HomeWidgetBridge({this.channel = defaultHomeWidgetChannel});

  Future<void> syncFromBoard(Board board, {DateTime? now}) async {
    try {
      await channel.invokeMethod<void>(
        'updateWidgets',
        {'snapshot': jsonEncode(buildWidgetSnapshot(board, now: now))},
      );
    } on MissingPluginException {
      // Ambiente sem implementação nativa (testes / desktop).
    } on PlatformException {
      // Não derruba o app se o launcher/sistema recusar a atualização do widget.
    }
  }

  Future<String?> consumePendingRoute() async {
    try {
      return await channel.invokeMethod<String>('consumePendingRoute');
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  void listenRoutes(void Function(String route) onRoute) {
    _routeHandler = onRoute;
    channel.setMethodCallHandler((call) async {
      if (call.method == 'onRoute' && call.arguments is String) {
        _routeHandler?.call(call.arguments as String);
      }
      return null;
    });
  }

  void disposeListener() {
    _routeHandler = null;
    channel.setMethodCallHandler(null);
  }

  Future<bool> requestPinWidget(String kind) async {
    try {
      return await channel.invokeMethod<bool>('requestPinWidget', {'kind': kind}) ?? false;
    } on MissingPluginException {
      return false;
    } on PlatformException {
      return false;
    }
  }
}
