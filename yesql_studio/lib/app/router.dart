import 'package:flutter/material.dart';
import 'package:yesql_studio/views/welcome/welcome_screen.dart';

import '../views/studio/studio_screen.dart';
class AppRouter {
  static const String welcome = '/';
  static const String studio = '/studio';

  static Route<dynamic> generateRoute(RouteSettings settings) {
    switch (settings.name) {
      case welcome:
        return MaterialPageRoute(builder: (_) => const WelcomeScreen());
      case studio:
        return MaterialPageRoute(builder: (_) => const StudioScreen());
      default:
        return MaterialPageRoute(
            builder: (_) => Scaffold(
                  body: Center(
                    child: Text('No route defined for ${settings.name}'),
                  ),
                ));
    }
  }

  static void rebuildAllChildren(BuildContext context) {
    void rebuild(Element el) {
      el.markNeedsBuild();
      el.visitChildren(rebuild);
    }

    (context as Element).visitChildren(rebuild);
  }
}
