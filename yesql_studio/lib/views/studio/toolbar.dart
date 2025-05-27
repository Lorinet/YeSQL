import 'package:flutter/material.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/ui/spacer.dart';

import '../../app/colors.dart';
import '../../data/server.dart';

class Toolbar extends StatelessWidget implements PreferredSizeWidget {
  final Server server;
  const Toolbar({super.key, required this.server});

  @override
  Widget build(BuildContext context) {
    return AppBar(
      automaticallyImplyLeading: false,
      title: Row(
        children: [
          PhosphorIcon(
            PhosphorIconsBold.database,
            color: AppColors.orange,
            size: 28,
          ),
          const WidgetSpacer(width: 6),
          Text("YeSQL Studio", style: AppFonts.toolbarTitle),
        ],
      ),
      elevation: 0,
      backgroundColor: AppColors.background,
    );
  }

  @override
  Size get preferredSize => const Size.fromHeight(58);
}
