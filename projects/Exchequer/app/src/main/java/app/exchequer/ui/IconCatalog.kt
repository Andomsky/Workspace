package app.exchequer.ui

import androidx.annotation.DrawableRes
import app.exchequer.R

/** Иконка из набора владельца. [edge]: её силуэт для окантовки в стиле «Кольцо». */
data class AppIcon(val name: String, @DrawableRes val image: Int, @DrawableRes val edge: Int)

data class IconGroup(val title: String, val icons: List<AppIcon>)

object IconCatalog {
    val groups: List<IconGroup> = listOf(
        IconGroup(
            "Финансы",
            listOf(
                AppIcon("bank", R.drawable.cat_bank, R.drawable.cat_bank_edge),
                AppIcon("wallet", R.drawable.cat_wallet, R.drawable.cat_wallet_edge),
                AppIcon("coins", R.drawable.cat_coins, R.drawable.cat_coins_edge),
                AppIcon("cards", R.drawable.cat_cards, R.drawable.cat_cards_edge),
                AppIcon("money_bag", R.drawable.cat_money_bag, R.drawable.cat_money_bag_edge),
                AppIcon("piggy", R.drawable.cat_piggy, R.drawable.cat_piggy_edge),
                AppIcon("growth", R.drawable.cat_growth, R.drawable.cat_growth_edge),
                AppIcon("pie", R.drawable.cat_pie, R.drawable.cat_pie_edge),
                AppIcon("receipt", R.drawable.cat_receipt, R.drawable.cat_receipt_edge),
                AppIcon("calendar", R.drawable.cat_calendar, R.drawable.cat_calendar_edge),
                AppIcon("bell", R.drawable.cat_bell, R.drawable.cat_bell_edge),
            ),
        ),
        IconGroup(
            "Дом",
            listOf(
                AppIcon("house", R.drawable.cat_house, R.drawable.cat_house_edge),
                AppIcon("building", R.drawable.cat_building, R.drawable.cat_building_edge),
                AppIcon("keys", R.drawable.cat_keys, R.drawable.cat_keys_edge),
                AppIcon("bulb", R.drawable.cat_bulb, R.drawable.cat_bulb_edge),
                AppIcon("water", R.drawable.cat_water, R.drawable.cat_water_edge),
                AppIcon("wifi", R.drawable.cat_wifi, R.drawable.cat_wifi_edge),
                AppIcon("shield", R.drawable.cat_shield, R.drawable.cat_shield_edge),
                AppIcon("plant", R.drawable.cat_plant, R.drawable.cat_plant_edge),
                AppIcon("armchair", R.drawable.cat_armchair, R.drawable.cat_armchair_edge),
                AppIcon("paint_roller", R.drawable.cat_paint_roller, R.drawable.cat_paint_roller_edge),
                AppIcon("repair", R.drawable.cat_repair, R.drawable.cat_repair_edge),
            ),
        ),
        IconGroup(
            "Еда и напитки",
            listOf(
                AppIcon("basket", R.drawable.cat_basket, R.drawable.cat_basket_edge),
                AppIcon("cart", R.drawable.cat_cart, R.drawable.cat_cart_edge),
                AppIcon("shopping_bag", R.drawable.cat_shopping_bag, R.drawable.cat_shopping_bag_edge),
                AppIcon("cutlery", R.drawable.cat_cutlery, R.drawable.cat_cutlery_edge),
                AppIcon("coffee", R.drawable.cat_coffee, R.drawable.cat_coffee_edge),
                AppIcon("dish", R.drawable.cat_dish, R.drawable.cat_dish_edge),
                AppIcon("wine", R.drawable.cat_wine, R.drawable.cat_wine_edge),
                AppIcon("cocktail", R.drawable.cat_cocktail, R.drawable.cat_cocktail_edge),
                AppIcon("drink_cup", R.drawable.cat_drink_cup, R.drawable.cat_drink_cup_edge),
                AppIcon("cake", R.drawable.cat_cake, R.drawable.cat_cake_edge),
            ),
        ),
        IconGroup(
            "Транспорт",
            listOf(
                AppIcon("car", R.drawable.cat_car, R.drawable.cat_car_edge),
                AppIcon("bus", R.drawable.cat_bus, R.drawable.cat_bus_edge),
                AppIcon("plane", R.drawable.cat_plane, R.drawable.cat_plane_edge),
            ),
        ),
        IconGroup(
            "Одежда и красота",
            listOf(
                AppIcon("dress", R.drawable.cat_dress, R.drawable.cat_dress_edge),
                AppIcon("shoe", R.drawable.cat_shoe, R.drawable.cat_shoe_edge),
                AppIcon("perfume", R.drawable.cat_perfume, R.drawable.cat_perfume_edge),
                AppIcon("watch", R.drawable.cat_watch, R.drawable.cat_watch_edge),
                AppIcon("ring", R.drawable.cat_ring, R.drawable.cat_ring_edge),
                AppIcon("lotus", R.drawable.cat_lotus, R.drawable.cat_lotus_edge),
            ),
        ),
        IconGroup(
            "Здоровье и спорт",
            listOf(
                AppIcon("first_aid", R.drawable.cat_first_aid, R.drawable.cat_first_aid_edge),
                AppIcon("pills", R.drawable.cat_pills, R.drawable.cat_pills_edge),
                AppIcon("heart", R.drawable.cat_heart, R.drawable.cat_heart_edge),
                AppIcon("dumbbell", R.drawable.cat_dumbbell, R.drawable.cat_dumbbell_edge),
            ),
        ),
        IconGroup(
            "Учёба",
            listOf(
                AppIcon("books", R.drawable.cat_books, R.drawable.cat_books_edge),
                AppIcon("graduation", R.drawable.cat_graduation, R.drawable.cat_graduation_edge),
            ),
        ),
        IconGroup(
            "Отдых",
            listOf(
                AppIcon("gamepad", R.drawable.cat_gamepad, R.drawable.cat_gamepad_edge),
                AppIcon("headphones", R.drawable.cat_headphones, R.drawable.cat_headphones_edge),
                AppIcon("clapper", R.drawable.cat_clapper, R.drawable.cat_clapper_edge),
                AppIcon("music", R.drawable.cat_music, R.drawable.cat_music_edge),
                AppIcon("camera", R.drawable.cat_camera, R.drawable.cat_camera_edge),
                AppIcon("globe", R.drawable.cat_globe, R.drawable.cat_globe_edge),
                AppIcon("palm", R.drawable.cat_palm, R.drawable.cat_palm_edge),
                AppIcon("beach", R.drawable.cat_beach, R.drawable.cat_beach_edge),
                AppIcon("gift", R.drawable.cat_gift, R.drawable.cat_gift_edge),
            ),
        ),
        IconGroup(
            "Семья и природа",
            listOf(
                AppIcon("people", R.drawable.cat_people, R.drawable.cat_people_edge),
                AppIcon("baby", R.drawable.cat_baby, R.drawable.cat_baby_edge),
                AppIcon("paw", R.drawable.cat_paw, R.drawable.cat_paw_edge),
                AppIcon("sprout", R.drawable.cat_sprout, R.drawable.cat_sprout_edge),
            ),
        ),
    )

    private val byName = groups.flatMap { it.icons }.associateBy { it.name }

    /** Неизвестное имя (например, из копии более новой версии) заменяется монетами. */
    operator fun get(name: String): AppIcon = byName[name] ?: byName.getValue("coins")
}
