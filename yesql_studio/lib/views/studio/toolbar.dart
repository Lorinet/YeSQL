import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:phosphor_flutter/phosphor_flutter.dart';
import 'package:yesql_studio/app/fonts.dart';
import 'package:yesql_studio/riverpods/server_provider.dart';
import 'package:yesql_studio/ui/spacer.dart';

import '../../app/colors.dart';
import '../../data/server.dart';

class Toolbar extends ConsumerWidget implements PreferredSizeWidget {
  final Server server;

  const Toolbar({super.key, required this.server});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    Server? server = ref.watch(serverProvider).server;
    return AppBar(
      automaticallyImplyLeading: false,
      title: Row(
        crossAxisAlignment: CrossAxisAlignment.center,
        children: [
          PhosphorIcon(
            PhosphorIconsBold.database,
            color: AppColors.darkGreen,
            size: 28,
          ),
          const WidgetSpacer(width: 6),
          Text("YeSQL Studio", style: AppFonts.toolbarTitle),
          if (server != null) ...[
            const WidgetSpacer(width: 16),
            Padding(
              padding: const EdgeInsets.only(top: 4),
              child: Text(
                "${server.host} >>= ",
                style: AppFonts.code.copyWith(
                  color: AppColors.gray,
                  fontWeight: FontWeight.w500,
                  fontSize: 18,
                ),
              ),
            ),
          ],
        ],
      ),
      elevation: 0,
      backgroundColor: AppColors.lightGreen,
    );
  }

  @override
  Size get preferredSize => const Size.fromHeight(58);
}
